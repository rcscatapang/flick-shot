//! Reads the displays with ScreenCaptureKit.

use std::{
    sync::mpsc::{self, Receiver, RecvTimeoutError},
    time::Duration,
};

use block2::RcBlock;
use objc2::{rc::Retained, AllocAnyThread};
use objc2_core_foundation::CGRect;
use objc2_core_graphics::{
    CGEvent, CGImage, CGPreflightScreenCaptureAccess, CGRequestScreenCaptureAccess,
};
use objc2_foundation::{NSArray, NSError};
use objc2_screen_capture_kit::{
    SCContentFilter, SCDisplay, SCRunningApplication, SCScreenshotManager, SCShareableContent,
    SCStreamConfiguration,
};

use crate::{
    geometry::{Point, Rect},
    picture::Picture,
};

const TIMEOUT: Duration = Duration::from_secs(5);

#[derive(Debug, thiserror::Error)]
pub enum ScreenError {
    #[error("macOS could not capture the screen: {0}")]
    System(String),
    #[error("macOS did not answer in time.")]
    Timeout,
}

#[derive(Clone, Copy, Debug)]
pub struct Display {
    pub id: u32,
    pub frame: Rect,
    /// Pixels per point.
    pub scale: f64,
}

#[derive(Clone, Debug)]
pub struct Frozen {
    pub display: Display,
    pub picture: Picture,
}

pub fn has_permission() -> bool {
    CGPreflightScreenCaptureAccess()
}

/// macOS shows its own question the first time, and does nothing after that.
pub fn request_permission() -> bool {
    CGRequestScreenCaptureAccess()
}

/// Where the pointer is on the whole desktop, in points.
pub fn pointer() -> Point {
    let event = CGEvent::new(None);
    let point = CGEvent::location(event.as_deref());
    Point {
        x: point.x,
        y: point.y,
    }
}

/// Captures every display at the same time, without Flick's own windows. Blocks,
/// so call it off the main thread.
pub fn freeze() -> Result<Vec<Frozen>, ScreenError> {
    let content = shareable_content()?;
    // SAFETY: plain getters on objects that ScreenCaptureKit returned.
    let displays = unsafe { content.displays() };
    let own = own_application(&content);
    let captures: Vec<_> = displays
        .iter()
        .map(|display| start_capture(&display, &own))
        .collect();
    captures
        .into_iter()
        .map(|(display, answer)| {
            let picture = receive(&answer)?;
            Ok(Frozen { display, picture })
        })
        .collect()
}

type Answer<T> = Receiver<Result<T, String>>;

fn receive<T>(answer: &Answer<T>) -> Result<T, ScreenError> {
    match answer.recv_timeout(TIMEOUT) {
        Ok(result) => result.map_err(ScreenError::System),
        Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => {
            Err(ScreenError::Timeout)
        }
    }
}

fn shareable_content() -> Result<Retained<SCShareableContent>, ScreenError> {
    let (sender, answer) = mpsc::channel();
    let handler = RcBlock::new(
        move |content: *mut SCShareableContent, error: *mut NSError| {
            // SAFETY: ScreenCaptureKit passes null or a valid object.
            let content = unsafe { Retained::retain(content) }.ok_or_else(|| describe(error));
            let _ = sender.send(content);
        },
    );
    // SAFETY: the handler takes the types that this method documents.
    unsafe {
        SCShareableContent::getShareableContentExcludingDesktopWindows_onScreenWindowsOnly_completionHandler(
            false, true, &handler,
        );
    }
    receive(&answer)
}

/// Flick itself, so that its windows stay out of the picture.
fn own_application(content: &SCShareableContent) -> Retained<NSArray<SCRunningApplication>> {
    let pid = std::process::id() as i32;
    // SAFETY: plain getters on objects that ScreenCaptureKit returned.
    let own: Vec<_> = unsafe { content.applications() }
        .iter()
        .filter(|app| unsafe { app.processID() } == pid)
        .collect();
    NSArray::from_retained_slice(&own)
}

fn start_capture(
    display: &SCDisplay,
    excluded: &NSArray<SCRunningApplication>,
) -> (Display, Answer<Picture>) {
    // SAFETY: the arguments have the types that ScreenCaptureKit documents.
    unsafe {
        let filter = SCContentFilter::initWithDisplay_excludingApplications_exceptingWindows(
            SCContentFilter::alloc(),
            display,
            excluded,
            &NSArray::new(),
        );
        let info = Display {
            id: display.displayID(),
            frame: from_cg(display.frame()),
            scale: f64::from(filter.pointPixelScale()),
        };
        // Without a size, the picture can be smaller than the display.
        let config = SCStreamConfiguration::new();
        config.setWidth((info.frame.width * info.scale).round() as usize);
        config.setHeight((info.frame.height * info.scale).round() as usize);
        config.setShowsCursor(false);
        (info, capture_image(&filter, &config))
    }
}

fn capture_image(filter: &SCContentFilter, config: &SCStreamConfiguration) -> Answer<Picture> {
    let (sender, answer) = mpsc::channel();
    let handler = RcBlock::new(move |image: *mut CGImage, error: *mut NSError| {
        // SAFETY: ScreenCaptureKit passes null or a valid image.
        let picture = unsafe { Picture::from_ptr(image) }.ok_or_else(|| describe(error));
        let _ = sender.send(picture);
    });
    // SAFETY: the handler takes the types that this method documents.
    unsafe {
        SCScreenshotManager::captureImageWithFilter_configuration_completionHandler(
            filter,
            config,
            Some(&handler),
        );
    }
    answer
}

fn describe(error: *mut NSError) -> String {
    // SAFETY: ScreenCaptureKit passes null or a valid error.
    match unsafe { error.as_ref() } {
        Some(error) => error.localizedDescription().to_string(),
        None => "no reason was given".to_owned(),
    }
}

fn from_cg(rect: CGRect) -> Rect {
    Rect {
        x: rect.origin.x,
        y: rect.origin.y,
        width: rect.size.width,
        height: rect.size.height,
    }
}
