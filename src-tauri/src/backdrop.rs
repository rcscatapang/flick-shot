//! A picture that AppKit draws below a transparent page.

use std::ffi::c_void;

use objc2::{runtime::AnyObject, MainThreadMarker, MainThreadOnly};
use objc2_app_kit::{
    NSAutoresizingMaskOptions, NSUserInterfaceItemIdentification, NSView, NSWindowOrderingMode,
};
use objc2_core_graphics::CGImage;
use objc2_foundation::ns_string;

use crate::picture::Picture;

/// Shows the picture below the page, at the full sharpness of the display and
/// without a copy for the page.
pub fn show(content: &NSView, picture: &Picture, mtm: MainThreadMarker) {
    remove(content);
    let view = NSView::initWithFrame(NSView::alloc(mtm), content.bounds());
    view.setIdentifier(Some(ns_string!("picture")));
    view.setAutoresizingMask(
        NSAutoresizingMaskOptions::ViewWidthSizable | NSAutoresizingMaskOptions::ViewHeightSizable,
    );
    view.setWantsLayer(true);
    if let Some(layer) = view.layer() {
        let image: *const CGImage = picture.image();
        // SAFETY: a layer's contents can be a CGImage, and every CGImage is an object.
        unsafe { layer.setContents(Some(&*image.cast::<c_void>().cast::<AnyObject>())) };
    }
    content.addSubview_positioned_relativeTo(&view, NSWindowOrderingMode::Below, None);
}

pub fn remove(content: &NSView) {
    for view in content.subviews() {
        let is_picture = view
            .identifier()
            .is_some_and(|identifier| identifier.isEqualToString(ns_string!("picture")));
        if is_picture {
            view.removeFromSuperview();
        }
    }
}
