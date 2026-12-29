//! One image in its original pixels and color profile.

use std::ptr::NonNull;

use objc2_core_foundation::{
    CFBoolean, CFData, CFDictionary, CFMutableData, CFNumber, CFRetained, CFString, CFType,
    CGPoint, CGRect, CGSize,
};
use objc2_core_graphics::CGImage;
use objc2_image_io::{
    kCGImageDestinationLossyCompressionQuality, kCGImagePropertyDPIHeight,
    kCGImagePropertyDPIWidth, kCGImageSourceCreateThumbnailFromImageAlways,
    kCGImageSourceCreateThumbnailWithTransform, kCGImageSourceThumbnailMaxPixelSize,
    CGImageDestination, CGImageSource,
};

use crate::{canvas::Canvas, geometry::PixelRect};

/// The resolution of a display with one pixel per point.
const BASE_DPI: f64 = 72.0;
/// The most pixels of a picture from a file. The longest scrolling capture of
/// the widest display has fewer, and each pixel takes four bytes of memory.
const MOST_PIXELS: usize = 1 << 28;

#[derive(Debug, thiserror::Error)]
pub enum PictureError {
    #[error("The image could not be written.")]
    Encode,
    #[error("The image could not be read.")]
    Decode,
    #[error("The image is too large.")]
    TooLarge,
    #[error("The area is outside the image.")]
    Crop,
    #[error("The image could not be drawn.")]
    Draw,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Format {
    Png,
    Jpeg {
        /// From 0 to 1.
        quality: f64,
    },
    /// Not compressed, so a page can show it sooner. Never saved.
    Bmp,
}

impl Format {
    fn type_identifier(self) -> &'static str {
        match self {
            Format::Png => "public.png",
            Format::Jpeg { .. } => "public.jpeg",
            Format::Bmp => "com.microsoft.bmp",
        }
    }
}

/// The red, green, blue, and alpha values of a picture, row by row.
#[derive(Clone)]
pub struct Pixels {
    pub width: usize,
    pub height: usize,
    pub bytes: Vec<u8>,
}

impl Pixels {
    /// Swaps rows and columns.
    pub fn transposed(&self) -> Pixels {
        /// Small blocks stay in the processor's cache, which is much faster.
        const BLOCK: usize = 32;

        let mut bytes = vec![0; self.bytes.len()];
        for top in (0..self.height).step_by(BLOCK) {
            for left in (0..self.width).step_by(BLOCK) {
                for y in top..(top + BLOCK).min(self.height) {
                    for x in left..(left + BLOCK).min(self.width) {
                        let from = (y * self.width + x) * 4;
                        let to = (x * self.height + y) * 4;
                        bytes[to..to + 4].copy_from_slice(&self.bytes[from..from + 4]);
                    }
                }
            }
        }
        Pixels {
            width: self.height,
            height: self.width,
            bytes,
        }
    }
}

#[derive(Clone, Debug)]
pub struct Picture(CFRetained<CGImage>);

impl Picture {
    pub fn new(image: CFRetained<CGImage>) -> Self {
        Self(image)
    }

    pub fn image(&self) -> &CGImage {
        &self.0
    }

    pub fn size(&self) -> (usize, usize) {
        (
            CGImage::width(Some(&self.0)),
            CGImage::height(Some(&self.0)),
        )
    }

    /// Shares the pixels with the original, so it is exact and takes no time.
    pub fn crop(&self, area: PixelRect) -> Result<Picture, PictureError> {
        let rect = CGRect::new(
            CGPoint::new(area.x as f64, area.y as f64),
            CGSize::new(area.width as f64, area.height as f64),
        );
        CGImage::with_image_in_rect(Some(&self.0), rect)
            .map(Picture)
            .ok_or(PictureError::Crop)
    }

    pub fn pixels(&self) -> Result<Pixels, PictureError> {
        let (width, height) = self.size();
        let canvas = Canvas::new(width, height, self)?;
        canvas.draw(self, 0, 0);
        Ok(canvas.pixels())
    }

    /// `scale` is the number of pixels per point. The file carries it, so that
    /// other apps show a Retina capture at the size it had on screen.
    pub fn encode(&self, format: Format, scale: f64) -> Result<Vec<u8>, PictureError> {
        let data = CFMutableData::new(None, 0).ok_or(PictureError::Encode)?;
        let kind = CFString::from_static_str(format.type_identifier());
        let dpi = CFNumber::new_f64(BASE_DPI * scale);
        let quality = CFNumber::new_f64(match format {
            Format::Jpeg { quality } => quality,
            Format::Png | Format::Bmp => 1.0,
        });
        // SAFETY: the keys are constants of ImageIO, and it expects a number for each.
        let written = unsafe {
            let properties = CFDictionary::<CFString, CFType>::from_slices(
                &[
                    kCGImagePropertyDPIWidth,
                    kCGImagePropertyDPIHeight,
                    kCGImageDestinationLossyCompressionQuality,
                ],
                &[&dpi, &dpi, &quality],
            );
            let destination =
                CGImageDestination::with_data(&data, &kind, 1, None).ok_or(PictureError::Encode)?;
            destination.add_image(&self.0, Some(properties.as_opaque()));
            destination.finalize()
        };
        written.then(|| data.to_vec()).ok_or(PictureError::Encode)
    }

    pub fn decode(bytes: &[u8]) -> Result<Picture, PictureError> {
        let data = CFData::from_bytes(bytes);
        // SAFETY: no options are passed, so there is nothing of a wrong type.
        unsafe { CGImageSource::with_data(&data, None).and_then(|s| s.image_at_index(0, None)) }
            .map(Picture)
            .ok_or(PictureError::Decode)
    }

    /// For an image that Flick did not write. A small file can hold so many
    /// pixels that drawing them would fill the memory.
    pub fn decode_foreign(bytes: &[u8]) -> Result<Picture, PictureError> {
        let picture = Self::decode(bytes)?;
        let (width, height) = picture.size();
        if width.saturating_mul(height) > MOST_PIXELS {
            return Err(PictureError::TooLarge);
        }
        Ok(picture)
    }

    /// Reads an image that is at most `size` pixels wide and high. A photo is
    /// turned the way that its camera noted.
    pub fn decode_small(bytes: &[u8], size: usize) -> Result<Picture, PictureError> {
        let data = CFData::from_bytes(bytes);
        let yes = CFBoolean::new(true);
        let size = CFNumber::new_i64(size as i64);
        // SAFETY: the keys are constants of ImageIO, and each value has the type
        // that it documents.
        unsafe {
            let options = CFDictionary::<CFString, CFType>::from_slices(
                &[
                    kCGImageSourceCreateThumbnailFromImageAlways,
                    kCGImageSourceCreateThumbnailWithTransform,
                    kCGImageSourceThumbnailMaxPixelSize,
                ],
                &[yes, yes, &size],
            );
            CGImageSource::with_data(&data, None)
                .and_then(|source| source.thumbnail_at_index(0, Some(options.as_opaque())))
        }
        .map(Picture)
        .ok_or(PictureError::Decode)
    }

    /// A copy whose pixels are in memory. A picture from a file is decoded only
    /// when something draws it, which for AppKit is on the main thread.
    pub fn drawn(&self) -> Result<Picture, PictureError> {
        let (width, height) = self.size();
        let canvas = Canvas::new(width, height, self)?;
        canvas.draw(self, 0, 0);
        canvas.into_picture()
    }

    /// A copy that is at most `size` pixels wide and high.
    pub fn fit(&self, size: usize) -> Result<Picture, PictureError> {
        let (width, height) = self.size();
        let ratio = size as f64 / width.max(height) as f64;
        if ratio >= 1.0 {
            return Ok(self.clone());
        }
        let shrink = |side: usize| ((side as f64 * ratio).round() as usize).max(1);
        let canvas = Canvas::new(shrink(width), shrink(height), self)?;
        canvas.draw_scaled(self, 0, 0, shrink(width), shrink(height));
        canvas.into_picture()
    }

    /// # Safety
    /// `image` must be null or point to a valid image.
    pub unsafe fn from_ptr(image: *mut CGImage) -> Option<Picture> {
        NonNull::new(image).map(|image| Picture::new(CFRetained::retain(image)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas::testing::{picture_of, pixels_of};

    /// Three pixels wide and two high, each of another color.
    const PIXELS: [u8; 24] = [
        250, 0, 0, 255, 0, 250, 0, 255, 0, 0, 250, 255, //
        10, 20, 30, 255, 40, 50, 60, 255, 70, 80, 90, 255,
    ];

    #[test]
    fn a_crop_has_the_exact_pixels() {
        let area = PixelRect {
            x: 1,
            y: 1,
            width: 2,
            height: 1,
        };
        let crop = picture_of(3, 2, &PIXELS).crop(area).unwrap();
        assert_eq!(pixels_of(&crop), PIXELS[16..24]);
    }

    #[test]
    fn rows_and_columns_can_be_swapped() {
        let swapped = picture_of(3, 2, &PIXELS).pixels().unwrap().transposed();
        assert_eq!((swapped.width, swapped.height), (2, 3));
        let reds: Vec<u8> = swapped.bytes.chunks(4).map(|pixel| pixel[0]).collect();
        assert_eq!(reds, [250, 10, 0, 40, 0, 70]);
    }

    #[test]
    fn a_small_copy_keeps_the_proportions() {
        let wide = picture_of(100, 1, &[9; 400]);
        assert_eq!(wide.fit(50).unwrap().size(), (50, 1));
        assert_eq!(wide.fit(200).unwrap().size(), (100, 1));
    }

    #[test]
    fn a_photo_is_turned_the_way_its_camera_noted() {
        /// An Exif block with one entry: the orientation is 6, a quarter turn.
        const TURNED: &[u8] = b"\xff\xe1\x00\x22Exif\0\0MM\0\x2a\0\0\0\x08\
            \0\x01\x01\x12\0\x03\0\0\0\x01\0\x06\0\0\0\0\0\0";

        let mut photo = picture_of(4, 2, &[200; 32])
            .encode(Format::Jpeg { quality: 1.0 }, 1.0)
            .unwrap();
        assert_eq!(Picture::decode_small(&photo, 100).unwrap().size(), (4, 2));
        photo.splice(2..2, TURNED.iter().copied());
        assert_eq!(Picture::decode_small(&photo, 100).unwrap().size(), (2, 4));
        assert_eq!(Picture::decode_small(&photo, 2).unwrap().size(), (1, 2));
    }

    #[test]
    fn a_small_file_with_too_many_pixels_is_refused() {
        let bitmap = |side: u32| {
            let mut bytes = b"BM".to_vec();
            for value in [54, 0, 54, 40, side, side, 0x0018_0001, 0, 0, 0, 0, 0, 0] {
                bytes.extend_from_slice(&u32::to_le_bytes(value));
            }
            bytes.resize(200, 0);
            bytes
        };
        assert!(Picture::decode_foreign(&bitmap(4)).is_ok());
        assert!(matches!(
            Picture::decode_foreign(&bitmap(20_000)),
            Err(PictureError::TooLarge)
        ));
    }

    #[test]
    fn a_png_keeps_every_pixel_and_the_scale() {
        let png = picture_of(3, 2, &PIXELS).encode(Format::Png, 2.0).unwrap();
        // The pHYs chunk holds pixels per meter: 144 dpi is 5669.
        let chunk = png.windows(4).position(|name| name == b"pHYs").unwrap();
        assert_eq!(png[chunk + 4..chunk + 8], 5669_u32.to_be_bytes());
        assert_eq!(pixels_of(&Picture::decode(&png).unwrap()), PIXELS);
    }
}
