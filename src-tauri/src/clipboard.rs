//! Puts captures on the clipboard.

use objc2_app_kit::{NSPasteboard, NSPasteboardTypePNG};
use objc2_foundation::NSData;

#[derive(Debug, thiserror::Error)]
#[error("The clipboard could not be changed.")]
pub struct ClipboardError;

pub fn copy_png(bytes: &[u8]) -> Result<(), ClipboardError> {
    let pasteboard = NSPasteboard::generalPasteboard();
    pasteboard.clearContents();
    // SAFETY: the type is a constant of AppKit.
    let copied = pasteboard.setData_forType(Some(&NSData::with_bytes(bytes)), unsafe {
        NSPasteboardTypePNG
    });
    copied.then_some(()).ok_or(ClipboardError)
}
