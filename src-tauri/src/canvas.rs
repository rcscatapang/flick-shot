//! A bitmap to draw pictures on. Positions count from the top left, in pixels.

use std::{ptr, slice};

use objc2_core_foundation::{CFRetained, CGAffineTransform, CGPoint, CGRect, CGSize};
use objc2_core_graphics::{
    kCGColorSpaceSRGB, CGBitmapContextCreate, CGBitmapContextCreateImage,
    CGBitmapContextGetBytesPerRow, CGBitmapContextGetData, CGColor, CGColorSpace, CGContext,
    CGImage, CGImageAlphaInfo, CGInterpolationQuality, CGPath,
};

use crate::{
    geometry::PixelRect,
    picture::{Picture, PictureError, Pixels},
};

pub struct Canvas {
    context: CFRetained<CGContext>,
    width: usize,
    height: usize,
}

/// A soft shadow below what is drawn, in pixels.
#[derive(Clone, Copy)]
pub struct Shadow {
    pub drop: f64,
    pub blur: f64,
    pub opacity: f64,
}

impl Canvas {
    /// An empty canvas with the color profile of `like`, so that pictures from
    /// the same display keep their exact values.
    pub fn new(width: usize, height: usize, like: &Picture) -> Result<Canvas, PictureError> {
        let space = CGImage::color_space(Some(like.image()))
            .or_else(CGColorSpace::new_device_rgb)
            .ok_or(PictureError::Draw)?;
        Self::with_space(width, height, &space)
    }

    pub fn srgb(width: usize, height: usize) -> Result<Canvas, PictureError> {
        // SAFETY: the name is a constant of CoreGraphics.
        let space = CGColorSpace::with_name(Some(unsafe { kCGColorSpaceSRGB }))
            .ok_or(PictureError::Draw)?;
        Self::with_space(width, height, &space)
    }

    fn with_space(
        width: usize,
        height: usize,
        space: &CGColorSpace,
    ) -> Result<Canvas, PictureError> {
        // SAFETY: a null pointer makes CoreGraphics allocate the memory itself.
        let context = unsafe {
            CGBitmapContextCreate(
                ptr::null_mut(),
                width,
                height,
                8,
                0,
                Some(space),
                CGImageAlphaInfo::PremultipliedLast.0,
            )
        };
        let context = context.ok_or(PictureError::Draw)?;
        CGContext::set_interpolation_quality(Some(&context), CGInterpolationQuality::High);
        Ok(Canvas {
            context,
            width,
            height,
        })
    }

    pub fn draw(&self, picture: &Picture, x: usize, y: usize) {
        let (width, height) = picture.size();
        self.draw_scaled(picture, x, y, width, height);
    }

    pub fn draw_scaled(&self, picture: &Picture, x: usize, y: usize, width: usize, height: usize) {
        CGContext::draw_image(
            Some(&self.context),
            self.rect(x, y, width, height),
            Some(picture.image()),
        );
    }

    /// Draws the picture with round corners.
    pub fn draw_rounded(&self, picture: &Picture, x: usize, y: usize, radius: f64) {
        let (width, height) = picture.size();
        let area = self.rect(x, y, width, height);
        // CoreGraphics stops the program for a radius that does not fit.
        let radius = radius.clamp(0.0, width.min(height) as f64 / 2.0);
        // SAFETY: a null transform means none.
        let corners = unsafe { CGPath::with_rounded_rect(area, radius, radius, std::ptr::null()) };
        let context = Some(&*self.context);
        CGContext::save_g_state(context);
        CGContext::add_path(context, Some(&corners));
        CGContext::clip(context);
        self.draw(picture, x, y);
        CGContext::restore_g_state(context);
    }

    /// Draws the picture mirrored if `flipped`, then turned clockwise by
    /// quarters, with the point `x`, `y` of the result in the corner. Pixels
    /// keep their exact values.
    pub fn draw_turned(&self, picture: &Picture, x: usize, y: usize, turns: u8, flipped: bool) {
        let (width, height) = picture.size();
        let (width, height) = (width as f64, height as f64);
        let (sin, cos) = [(0.0, 1.0), (1.0, 0.0), (0.0, -1.0), (-1.0, 0.0)][usize::from(turns % 4)];
        let (turned_width, turned_height) = if turns.is_multiple_of(2) {
            (width, height)
        } else {
            (height, width)
        };
        let mirror = if flipped { -1.0 } else { 1.0 };
        // CoreGraphics counts from the bottom, so a clockwise turn is negative.
        let turn = CGAffineTransform {
            a: cos * mirror,
            b: -sin * mirror,
            c: sin,
            d: cos,
            tx: turned_width / 2.0 - x as f64,
            ty: self.height as f64 - turned_height / 2.0 + y as f64,
        };
        let context = Some(&*self.context);
        CGContext::save_g_state(context);
        CGContext::set_interpolation_quality(context, CGInterpolationQuality::None);
        CGContext::concat_ctm(context, turn);
        let centered = CGRect::new(
            CGPoint::new(-width / 2.0, -height / 2.0),
            CGSize::new(width, height),
        );
        CGContext::draw_image(context, centered, Some(picture.image()));
        CGContext::restore_g_state(context);
    }

    /// Fills an area with an opaque gray, from 0 for black to 1 for white.
    pub fn fill(&self, area: PixelRect, gray: f64) {
        let context = Some(&*self.context);
        CGContext::set_fill_color_with_color(
            context,
            Some(&CGColor::new_srgb(gray, gray, gray, 1.0)),
        );
        CGContext::fill_rect(context, self.rect(area.x, area.y, area.width, area.height));
    }

    pub fn set_shadow(&self, shadow: Shadow) {
        CGContext::set_shadow_with_color(
            Some(&self.context),
            CGSize::new(0.0, -shadow.drop),
            shadow.blur,
            Some(&CGColor::new_srgb(0.0, 0.0, 0.0, shadow.opacity)),
        );
    }

    /// CoreGraphics counts from the bottom left.
    fn rect(&self, x: usize, y: usize, width: usize, height: usize) -> CGRect {
        let bottom = self.height as f64 - (y + height) as f64;
        CGRect::new(
            CGPoint::new(x as f64, bottom),
            CGSize::new(width as f64, height as f64),
        )
    }

    /// Replaces the whole canvas.
    pub fn set_pixels(&mut self, pixels: &[u8]) {
        assert_eq!(pixels.len(), self.width * self.height * 4);
        let (data, stride) = self.memory();
        for (index, row) in pixels.chunks_exact(self.width * 4).enumerate() {
            // SAFETY: each row fits in the context's `stride * height` bytes.
            unsafe { ptr::copy_nonoverlapping(row.as_ptr(), data.add(index * stride), row.len()) };
        }
    }

    pub fn pixels(&self) -> Pixels {
        let (data, stride) = self.memory();
        // SAFETY: the context owns `stride * height` bytes while it lives.
        let memory = unsafe { slice::from_raw_parts(data, stride * self.height) };
        let mut bytes = Vec::with_capacity(self.width * self.height * 4);
        for row in memory.chunks_exact(stride) {
            bytes.extend_from_slice(&row[..self.width * 4]);
        }
        Pixels {
            width: self.width,
            height: self.height,
            bytes,
        }
    }

    /// Where the pixels are, and the number of bytes for each row.
    fn memory(&self) -> (*mut u8, usize) {
        let context = Some(&*self.context);
        (
            CGBitmapContextGetData(context).cast(),
            CGBitmapContextGetBytesPerRow(context),
        )
    }

    pub fn into_picture(self) -> Result<Picture, PictureError> {
        CGBitmapContextCreateImage(Some(&self.context))
            .map(Picture::new)
            .ok_or(PictureError::Draw)
    }
}

#[cfg(test)]
pub mod testing {
    use super::*;

    /// A picture with these red, green, blue, and alpha values.
    pub fn picture_of(width: usize, height: usize, pixels: &[u8]) -> Picture {
        let mut canvas = Canvas::srgb(width, height).unwrap();
        canvas.set_pixels(pixels);
        canvas.into_picture().unwrap()
    }

    pub fn pixels_of(picture: &Picture) -> Vec<u8> {
        picture.pixels().unwrap().bytes
    }
}
