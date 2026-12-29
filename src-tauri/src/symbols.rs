//! SF Symbols for the pages. macOS draws them, so they match its own apps.

use objc2_app_kit::{NSFontWeightMedium, NSImage, NSImageSymbolConfiguration, NSImageSymbolScale};
use objc2_foundation::NSString;
use tauri::{
    http::{header, Request, Response, StatusCode, Uri},
    UriSchemeContext, Wry,
};

use crate::{
    canvas::Canvas,
    picture::{Format, Picture, PictureError},
};

pub const SCHEME: &str = "symbol";
/// Pixels per point, for Retina displays.
const SCALE: f64 = 2.0;
/// The side of the square around a symbol, as a multiple of its point size. The
/// widest symbols need this much room. `icon.tsx` has the same number.
const ROOM: f64 = 1.5;
/// In points.
const LARGEST: f64 = 128.0;

/// Answers `symbol://localhost/trash?size=15` with a black PNG. The page uses it
/// as a mask, so its color does not matter.
pub fn respond(_: UriSchemeContext<Wry>, request: Request<Vec<u8>>) -> Response<Vec<u8>> {
    let png = asked(request.uri()).and_then(|(name, size)| draw(name, size).ok());
    let status = if png.is_some() {
        StatusCode::OK
    } else {
        eprintln!("there is no symbol for {}", request.uri());
        StatusCode::NOT_FOUND
    };
    let mut response = Response::new(png.unwrap_or_default());
    *response.status_mut() = status;
    let headers = response.headers_mut();
    headers.insert(
        header::CONTENT_TYPE,
        header::HeaderValue::from_static("image/png"),
    );
    // A page may use a mask from another origin only with this.
    headers.insert(
        header::ACCESS_CONTROL_ALLOW_ORIGIN,
        header::HeaderValue::from_static("*"),
    );
    response
}

/// The name and the point size in the address.
fn asked(address: &Uri) -> Option<(&str, f64)> {
    let name = address.path().strip_prefix('/')?;
    let size: f64 = address.query()?.strip_prefix("size=")?.parse().ok()?;
    (1.0..=LARGEST).contains(&size).then_some((name, size))
}

fn draw(name: &str, size: f64) -> Result<Vec<u8>, PictureError> {
    // SAFETY: the weight is a constant of AppKit.
    let weight = unsafe { NSFontWeightMedium };
    let style = NSImageSymbolConfiguration::configurationWithPointSize_weight_scale(
        size * SCALE,
        weight,
        NSImageSymbolScale::Medium,
    );
    let symbol = NSImage::imageWithSystemSymbolName_accessibilityDescription(
        &NSString::from_str(name),
        None,
    )
    .and_then(|symbol| symbol.imageWithSymbolConfiguration(&style))
    .ok_or(PictureError::Draw)?;
    // SAFETY: without a rectangle, AppKit uses the size of the image.
    let image =
        unsafe { symbol.CGImageForProposedRect_context_hints(std::ptr::null_mut(), None, None) }
            .ok_or(PictureError::Draw)?;
    let side = (size * SCALE * ROOM).round() as usize;
    let width = (symbol.size().width.round() as usize).min(side);
    let height = (symbol.size().height.round() as usize).min(side);
    let canvas = Canvas::srgb(side, side)?;
    canvas.draw_scaled(
        &Picture::new(image.into()),
        (side - width) / 2,
        (side - height) / 2,
        width,
        height,
    );
    canvas.into_picture()?.encode(Format::Png, SCALE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_address_needs_a_name_and_a_sensible_size() {
        let read = |address: &str| {
            let address: Uri = address.parse().unwrap();
            asked(&address).map(|(name, size)| (name.to_owned(), size))
        };
        assert_eq!(
            read("symbol://localhost/doc.on.doc?size=15"),
            Some(("doc.on.doc".to_owned(), 15.0))
        );
        for wrong in ["trash", "trash?size=0", "trash?size=1e9", "trash?size=NaN"] {
            assert_eq!(read(&format!("symbol://localhost/{wrong}")), None);
        }
    }
}
