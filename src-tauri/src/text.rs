//! Reads text and codes in a picture, on this Mac.

use std::{
    sync::mpsc::{self, RecvTimeoutError, Sender},
    thread,
    time::Duration,
};

use objc2::{runtime::AnyObject, AllocAnyThread};
use objc2_app_kit::NSWorkspace;
use objc2_foundation::{NSArray, NSDictionary, NSString, NSURL};
use objc2_vision::{
    VNDetectBarcodesRequest, VNImageOption, VNImageRequestHandler, VNRecognizeTextRequest,
    VNRequest, VNRequestTextRecognitionLevel,
};
use serde::Serialize;
use tauri::{AppHandle, Url};

use crate::{clipboard, library, picture::Picture, settings, thumbnails};

/// How long a read can take before a person hears about it.
const PATIENCE: Duration = Duration::from_secs(1);

#[derive(Debug, thiserror::Error)]
pub enum TextError {
    #[error("The text could not be read: {0}")]
    Vision(String),
    #[error("There is no text here.")]
    Nothing,
    #[error(transparent)]
    Clipboard(#[from] clipboard::ClipboardError),
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Found {
    /// From top to bottom.
    pub lines: Vec<String>,
    /// What QR codes and barcodes hold.
    pub codes: Vec<String>,
}

impl Found {
    /// A person who selects a code wants what is in it, not the words around it.
    fn wanted(&self, join_lines: bool) -> Option<String> {
        if !self.codes.is_empty() {
            return Some(self.codes.join("\n"));
        }
        let separator = if join_lines { " " } else { "\n" };
        (!self.lines.is_empty()).then(|| self.lines.join(separator))
    }
}

fn read(picture: &Picture) -> Result<Found, TextError> {
    let text = VNRecognizeTextRequest::new();
    text.setRecognitionLevel(VNRequestTextRecognitionLevel::Accurate);
    text.setAutomaticallyDetectsLanguage(true);
    // SAFETY: the request is created without a handler that it would call.
    let codes = unsafe { VNDetectBarcodesRequest::new() };
    let options = NSDictionary::<VNImageOption, AnyObject>::new();
    // SAFETY: there are no options of a wrong type.
    let handler = unsafe {
        VNImageRequestHandler::initWithCGImage_options(
            VNImageRequestHandler::alloc(),
            picture.image(),
            &options,
        )
    };
    let requests: [&VNRequest; 2] = [&text, &codes];
    handler
        .performRequests_error(&NSArray::from_slice(&requests))
        .map_err(|error| TextError::Vision(error.localizedDescription().to_string()))?;

    let lines = text.results().map_or_else(Vec::new, |lines| {
        lines
            .iter()
            .filter_map(|line| Some(line.topCandidates(1).firstObject()?.string().to_string()))
            .collect()
    });
    // SAFETY: the results belong to a request that is finished.
    let codes: Vec<String> = unsafe {
        codes.results().map_or_else(Vec::new, |codes| {
            codes
                .iter()
                .filter_map(|code| Some(code.payloadStringValue()?.to_string()))
                .collect()
        })
    };
    Ok(Found {
        lines,
        codes: distinct(codes),
    })
}

/// The same code can be in a picture more than once.
fn distinct(texts: Vec<String>) -> Vec<String> {
    let mut found = Vec::new();
    for text in texts {
        if !found.contains(&text) {
            found.push(text);
        }
    }
    found
}

/// macOS prepares its text model once for each app, which can take half a minute.
/// Every read after that is fast. Drop the result when the read is over.
fn announce_if_slow(app: &AppHandle) -> Sender<()> {
    let (finished, waiting) = mpsc::channel();
    let app = app.clone();
    thread::spawn(move || {
        if waiting.recv_timeout(PATIENCE) == Err(RecvTimeoutError::Timeout) {
            thumbnails::show_passing_notice(&app, "Reading the text. The first time takes longer.");
        }
    });
    finished
}

/// Copies the text of the picture and shows it. Without any, the clipboard keeps
/// what it has.
pub fn copy(app: &AppHandle, picture: &Picture) -> Result<(), TextError> {
    let finished = announce_if_slow(app);
    let found = read(picture);
    drop(finished);
    let found = found?;
    let joined = settings::current(app).join_lines;
    let wanted = found.wanted(joined).ok_or(TextError::Nothing)?;
    clipboard::copy_text(&wanted)?;
    thumbnails::show_text(app, found, wanted);
    Ok(())
}

/// Reads the capture as it looks after its last edit, so redacted text stays
/// hidden.
#[tauri::command(async)]
pub fn copy_capture_text(app: AppHandle, id: i64) -> Result<(), String> {
    copy(&app, &library::picture(&app, id)?).map_err(|e| e.to_string())
}

#[tauri::command(async)]
pub fn copy_text(text: String) -> Result<(), String> {
    clipboard::copy_text(&text).map_err(|e| e.to_string())
}

/// Opens a link from a code after a person clicked it. Other addresses can start
/// apps, so only web pages open.
#[tauri::command]
pub fn open_link(link: String) -> Result<(), String> {
    let url = web_page(&link).ok_or("This is not the address of a web page.")?;
    let url = NSURL::URLWithString(&NSString::from_str(url.as_str()));
    let opened = url.is_some_and(|url| NSWorkspace::sharedWorkspace().openURL(&url));
    opened
        .then_some(())
        .ok_or_else(|| "The link could not be opened.".to_owned())
}

fn web_page(link: &str) -> Option<Url> {
    let url = Url::parse(link).ok()?;
    matches!(url.scheme(), "http" | "https").then_some(url)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(lines: &[&str], codes: &[&str]) -> Found {
        let owned = |texts: &[&str]| texts.iter().map(|&text| text.to_owned()).collect();
        Found {
            lines: owned(lines),
            codes: owned(codes),
        }
    }

    #[test]
    fn a_code_wins_over_the_words_around_it() {
        let text = found(&["one", "two"], &[]);
        assert_eq!(text.wanted(false).as_deref(), Some("one\ntwo"));
        assert_eq!(text.wanted(true).as_deref(), Some("one two"));
        let code = found(&["Scan me"], &["https://example.com"]);
        assert_eq!(code.wanted(false).as_deref(), Some("https://example.com"));
        assert_eq!(found(&[], &[]).wanted(false), None);
    }

    #[test]
    fn a_code_that_appears_twice_counts_once() {
        let codes = ["a", "b", "a"].map(str::to_owned).to_vec();
        assert_eq!(distinct(codes), ["a", "b"]);
    }

    #[test]
    fn only_web_pages_open() {
        assert!(web_page("https://example.com/a?b=c").is_some());
        for link in [
            "file:///etc/passwd",
            "tel:123",
            "example.com",
            "javascript:1",
        ] {
            assert!(web_page(link).is_none(), "{link}");
        }
    }
}
