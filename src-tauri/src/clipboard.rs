//! Puts captures and their text on the clipboard.

use std::sync::{Mutex, PoisonError};

use objc2_app_kit::{NSPasteboard, NSPasteboardTypePNG, NSPasteboardTypeString};
use objc2_foundation::{NSData, NSString};
use tauri::{AppHandle, Manager};

#[derive(Debug, thiserror::Error)]
#[error("The clipboard could not be changed.")]
pub struct ClipboardError;

/// The capture that Flick copied last, and the number that the clipboard had
/// then. The number changes when any app copies something.
#[derive(Default)]
pub struct Copied(Mutex<Option<(i64, isize)>>);

impl Copied {
    fn copy(&self, pasteboard: &NSPasteboard, id: i64, png: &[u8]) -> Result<(), ClipboardError> {
        let number = pasteboard.clearContents();
        // SAFETY: the type is a constant of AppKit.
        let copied = pasteboard.setData_forType(Some(&NSData::with_bytes(png)), unsafe {
            NSPasteboardTypePNG
        });
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = copied.then_some((id, number));
        copied.then_some(()).ok_or(ClipboardError)
    }

    fn is_on(&self, pasteboard: &NSPasteboard, id: i64) -> bool {
        let copied = *self.0.lock().unwrap_or_else(PoisonError::into_inner);
        copied == Some((id, pasteboard.changeCount()))
    }
}

pub fn copy_capture(app: &AppHandle, id: i64, png: &[u8]) -> Result<(), ClipboardError> {
    app.state::<Copied>()
        .copy(&NSPasteboard::generalPasteboard(), id, png)
}

/// Whether the clipboard still has this capture from Flick.
pub fn has_capture(app: &AppHandle, id: i64) -> bool {
    app.state::<Copied>()
        .is_on(&NSPasteboard::generalPasteboard(), id)
}

pub fn copy_text(text: &str) -> Result<(), ClipboardError> {
    let pasteboard = NSPasteboard::generalPasteboard();
    pasteboard.clearContents();
    // SAFETY: the type is a constant of AppKit.
    let copied =
        pasteboard.setString_forType(&NSString::from_str(text), unsafe { NSPasteboardTypeString });
    copied.then_some(()).ok_or(ClipboardError)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_capture_is_on_the_clipboard_until_something_else_is_copied() {
        // Not the clipboard of the person who runs the tests.
        let pasteboard = NSPasteboard::pasteboardWithUniqueName();
        let copied = Copied::default();
        assert!(!copied.is_on(&pasteboard, 1));
        copied.copy(&pasteboard, 1, b"png").unwrap();
        assert!(copied.is_on(&pasteboard, 1));
        assert!(!copied.is_on(&pasteboard, 2));
        pasteboard.clearContents();
        assert!(!copied.is_on(&pasteboard, 1));
    }
}
