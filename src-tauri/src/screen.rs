//! Reads the displays with ScreenCaptureKit.

use std::{
    sync::mpsc::{self, Receiver, RecvTimeoutError},
    time::Duration,
};

use block2::RcBlock;
use objc2::{rc::Retained, runtime::AnyObject, AllocAnyThread, MainThreadMarker};
use objc2_app_kit::NSScreen;
use objc2_core_foundation::{CGPoint, CGRect, CGSize};
use objc2_core_graphics::{
    CGDisplayModelNumber, CGDisplaySerialNumber, CGDisplayVendorNumber, CGEvent,
    CGGetDisplaysWithPoint, CGImage, CGPreflightScreenCaptureAccess, CGRequestScreenCaptureAccess,
    CGWindowListCopyWindowInfo, CGWindowListOption,
};
use objc2_foundation::{ns_string, NSArray, NSDictionary, NSError, NSNumber, NSString};
use objc2_screen_capture_kit::{
    SCContentFilter, SCDisplay, SCRunningApplication, SCScreenshotManager, SCShareableContent,
    SCStreamConfiguration,
};

use crate::{
    geometry::{Point, Rect},
    picture::Picture,
};

const TIMEOUT: Duration = Duration::from_secs(5);
/// Normal and floating windows, without the Dock, the menu bar, and overlays.
const WINDOW_LAYERS: std::ops::RangeInclusive<f64> = 0.0..=8.0;
/// In points. Apps keep tiny windows that a person never sees.
const MIN_WINDOW: f64 = 40.0;

#[derive(Debug, thiserror::Error)]
pub enum ScreenError {
    #[error("macOS could not capture the screen: {0}")]
    System(String),
    #[error("macOS did not answer in time.")]
    Timeout,
    #[error("The window is closed.")]
    NoWindow,
    #[error("The display is not connected.")]
    NoDisplay,
}

/// An open window, in points on the whole desktop.
#[derive(Clone, Copy, Debug)]
pub struct Window {
    pub id: u32,
    pub frame: Rect,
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

/// The number that macOS gave to a display.
pub fn id_of(screen: &NSScreen) -> Option<u32> {
    let number = screen
        .deviceDescription()
        .objectForKey(ns_string!("NSScreenNumber"))?;
    Some(number.downcast_ref::<NSNumber>()?.unsignedIntValue())
}

/// The screen of a display, or the main one if it is not connected.
pub fn screen_of(display: Option<u32>, mtm: MainThreadMarker) -> Option<Retained<NSScreen>> {
    NSScreen::screens(mtm)
        .iter()
        .find(|screen| id_of(screen) == display)
        .or_else(|| NSScreen::mainScreen(mtm))
}

pub fn display_with_pointer() -> Option<u32> {
    let point = pointer();
    let mut display = 0;
    let mut count = 0;
    // SAFETY: there is room for the one display that is asked for.
    unsafe { CGGetDisplaysWithPoint(CGPoint::new(point.x, point.y), 1, &mut display, &mut count) };
    (count > 0).then_some(display)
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

/// Captures one area of a display many times, without Flick's own windows.
pub struct Camera {
    filter: Retained<SCContentFilter>,
    config: Retained<SCStreamConfiguration>,
}

impl Camera {
    /// `area` counts from the display's corner. `None` if it is empty. Blocks.
    pub fn new(display: Display, area: Rect) -> Result<Option<Camera>, ScreenError> {
        let scale = display.scale;
        let Some(pixels) = area.to_pixels(scale, display.frame.pixel_size(scale)) else {
            return Ok(None);
        };
        let content = shareable_content()?;
        // SAFETY: plain getters on objects that ScreenCaptureKit returned.
        let found = unsafe { content.displays() }
            .iter()
            .find(|found| unsafe { found.displayID() } == display.id)
            .ok_or(ScreenError::NoDisplay)?;
        let points = |pixels: usize| pixels as f64 / scale;
        let source = CGRect::new(
            CGPoint::new(points(pixels.x), points(pixels.y)),
            CGSize::new(points(pixels.width), points(pixels.height)),
        );
        // SAFETY: the arguments have the types that ScreenCaptureKit documents.
        unsafe {
            let config = SCStreamConfiguration::new();
            config.setSourceRect(source);
            config.setWidth(pixels.width);
            config.setHeight(pixels.height);
            config.setShowsCursor(false);
            Ok(Some(Camera {
                filter: display_filter(&found, &own_application(&content)),
                config,
            }))
        }
    }

    /// Blocks.
    pub fn shoot(&self) -> Result<Picture, ScreenError> {
        receive(&capture_image(&self.filter, &self.config))
    }
}

/// Captures a whole window, also the parts that other windows cover, with
/// transparent corners and without its shadow. Blocks.
pub fn capture_window(id: u32) -> Result<Picture, ScreenError> {
    let content = shareable_content()?;
    // SAFETY: plain getters on objects that ScreenCaptureKit returned.
    let window = unsafe { content.windows() }
        .iter()
        .find(|window| unsafe { window.windowID() } == id)
        .ok_or(ScreenError::NoWindow)?;
    // SAFETY: the arguments have the types that ScreenCaptureKit documents.
    let answer = unsafe {
        let filter =
            SCContentFilter::initWithDesktopIndependentWindow(SCContentFilter::alloc(), &window);
        let scale = f64::from(filter.pointPixelScale());
        let (width, height) = from_cg(filter.contentRect()).pixel_size(scale);
        let config = SCStreamConfiguration::new();
        config.setWidth(width);
        config.setHeight(height);
        config.setShowsCursor(false);
        config.setIgnoreShadowsSingleWindow(true);
        capture_image(&filter, &config)
    };
    receive(&answer)
}

/// The windows of other apps from front to back.
pub fn windows() -> Vec<Window> {
    let options =
        CGWindowListOption::OptionOnScreenOnly | CGWindowListOption::ExcludeDesktopElements;
    let Some(list) = CGWindowListCopyWindowInfo(options, 0) else {
        return Vec::new();
    };
    // SAFETY: CoreGraphics documents an array of dictionaries with string keys.
    let list: &NSArray<NSDictionary<NSString, AnyObject>> = unsafe { &*(&raw const *list).cast() };
    let own = f64::from(std::process::id());
    list.iter()
        .filter(|info| number(info, ns_string!("kCGWindowOwnerPID")) != Some(own))
        .filter(|info| {
            number(info, ns_string!("kCGWindowLayer"))
                .is_some_and(|layer| WINDOW_LAYERS.contains(&layer))
        })
        .filter(|info| number(info, ns_string!("kCGWindowAlpha")).is_some_and(|alpha| alpha > 0.0))
        .filter_map(|info| describe_window(&info))
        .filter(|window| window.frame.width >= MIN_WINDOW && window.frame.height >= MIN_WINDOW)
        .collect()
}

fn describe_window(info: &NSDictionary<NSString, AnyObject>) -> Option<Window> {
    let bounds = info.objectForKey(ns_string!("kCGWindowBounds"))?;
    // SAFETY: CoreGraphics documents a dictionary with string keys here.
    let bounds: &NSDictionary<NSString, AnyObject> = unsafe { &*(&raw const *bounds).cast() };
    Some(Window {
        id: number(info, ns_string!("kCGWindowNumber"))? as u32,
        frame: Rect {
            x: number(bounds, ns_string!("X"))?,
            y: number(bounds, ns_string!("Y"))?,
            width: number(bounds, ns_string!("Width"))?,
            height: number(bounds, ns_string!("Height"))?,
        },
    })
}

fn number(info: &NSDictionary<NSString, AnyObject>, key: &NSString) -> Option<f64> {
    Some(info.objectForKey(key)?.downcast_ref::<NSNumber>()?.as_f64())
}

/// Names the hardware of a display. The number that macOS gives a display can
/// change when it is connected again.
pub fn hardware(display: u32) -> String {
    format!(
        "{}-{}-{}",
        CGDisplayVendorNumber(display),
        CGDisplayModelNumber(display),
        CGDisplaySerialNumber(display)
    )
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

fn display_filter(
    display: &SCDisplay,
    excluded: &NSArray<SCRunningApplication>,
) -> Retained<SCContentFilter> {
    // SAFETY: the arguments have the types that ScreenCaptureKit documents.
    unsafe {
        SCContentFilter::initWithDisplay_excludingApplications_exceptingWindows(
            SCContentFilter::alloc(),
            display,
            excluded,
            &NSArray::new(),
        )
    }
}

fn start_capture(
    display: &SCDisplay,
    excluded: &NSArray<SCRunningApplication>,
) -> (Display, Answer<Picture>) {
    // SAFETY: the arguments have the types that ScreenCaptureKit documents.
    unsafe {
        let filter = display_filter(display, excluded);
        let info = Display {
            id: display.displayID(),
            frame: from_cg(display.frame()),
            scale: f64::from(filter.pointPixelScale()),
        };
        // Without a size, the picture can be smaller than the display.
        let (width, height) = info.frame.pixel_size(info.scale);
        let config = SCStreamConfiguration::new();
        config.setWidth(width);
        config.setHeight(height);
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
