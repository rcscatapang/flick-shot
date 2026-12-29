//! Puts an edit on the original picture, at full size.

use serde::Deserialize;

use crate::{
    canvas::Canvas,
    geometry::PixelRect,
    picture::{Picture, PictureError},
};

/// What the editor changed. The page draws the annotations itself and sends
/// them as one transparent picture, the overlay, if there are any.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Edit {
    /// Clockwise quarter turns, after the flip.
    pub turns: u8,
    /// Mirrored left and right.
    pub flipped: bool,
    /// The part of the turned picture that stays.
    pub crop: PixelRect,
    /// Counts from the corner of `crop`.
    pub redacted: Vec<PixelRect>,
    /// Where the picture goes on the backdrop.
    pub frame: Option<Frame>,
    /// Pixels of the result for each pixel before.
    pub output_scale: f64,
}

/// In pixels of the backdrop.
#[derive(Clone, Copy, Debug, Deserialize)]
pub struct Frame {
    pub x: usize,
    pub y: usize,
    /// How round the corners of the picture are.
    pub radius: f64,
}

/// Pixels without an annotation keep their exact values. Redacted pixels are
/// removed before the overlay is drawn, so that they are gone even if the
/// overlay leaves a gap.
pub fn render(
    original: &Picture,
    edit: &Edit,
    overlay: Option<&Picture>,
    backdrop: Option<&Picture>,
) -> Result<Picture, PictureError> {
    let PixelRect {
        x,
        y,
        width,
        height,
    } = edit.crop;
    if overlay.is_some_and(|overlay| overlay.size() != (width, height)) {
        return Err(PictureError::Draw);
    }
    let canvas = Canvas::new(width, height, original)?;
    canvas.draw_turned(original, x, y, edit.turns, edit.flipped);
    for area in &edit.redacted {
        canvas.fill(*area, 0.0);
    }
    if let Some(overlay) = overlay {
        canvas.draw(overlay, 0, 0);
    }
    let mut picture = canvas.into_picture()?;
    if let (Some(frame), Some(backdrop)) = (edit.frame, backdrop) {
        let (width, height) = backdrop.size();
        let canvas = Canvas::new(width, height, original)?;
        canvas.draw(backdrop, 0, 0);
        canvas.draw_rounded(&picture, frame.x, frame.y, frame.radius);
        picture = canvas.into_picture()?;
    }
    let (width, height) = picture.size();
    if edit.output_scale == 1.0 {
        return Ok(picture);
    }
    let scaled = |side: usize| ((side as f64 * edit.output_scale).round() as usize).max(1);
    let canvas = Canvas::new(scaled(width), scaled(height), &picture)?;
    canvas.draw_scaled(&picture, 0, 0, scaled(width), scaled(height));
    canvas.into_picture()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::canvas::testing::{picture_of, pixels_of};

    /// Three wide and two high. The red value of each pixel is its number:
    ///
    /// ```text
    /// 1 2 3
    /// 4 5 6
    /// ```
    fn original() -> Picture {
        let pixels: Vec<u8> = (1..=6).flat_map(|n| [n * 10, 0, 0, 255]).collect();
        picture_of(3, 2, &pixels)
    }

    fn whole(width: usize, height: usize) -> Edit {
        Edit {
            turns: 0,
            flipped: false,
            crop: PixelRect {
                x: 0,
                y: 0,
                width,
                height,
            },
            redacted: Vec::new(),
            frame: None,
            output_scale: 1.0,
        }
    }

    fn clear(width: usize, height: usize) -> Picture {
        picture_of(width, height, &vec![0; width * height * 4])
    }

    fn numbers(picture: &Picture) -> Vec<u8> {
        pixels_of(picture)
            .chunks(4)
            .map(|pixel| pixel[0] / 10)
            .collect()
    }

    #[test]
    fn untouched_pixels_match_the_original() {
        for overlay in [Some(&clear(3, 2)), None] {
            let result = render(&original(), &whole(3, 2), overlay, None).unwrap();
            assert_eq!(pixels_of(&result), pixels_of(&original()));
        }
    }

    #[test]
    fn a_picture_is_mirrored_first_and_then_turned() {
        let cases: [(u8, bool, [u8; 6]); 6] = [
            (1, false, [4, 1, 5, 2, 6, 3]),
            (2, false, [6, 5, 4, 3, 2, 1]),
            (3, false, [3, 6, 2, 5, 1, 4]),
            (0, true, [3, 2, 1, 6, 5, 4]),
            (1, true, [6, 3, 5, 2, 4, 1]),
            (3, true, [1, 4, 2, 5, 3, 6]),
        ];
        for (turns, flipped, expected) in cases {
            let (width, height) = if turns % 2 == 0 { (3, 2) } else { (2, 3) };
            let edit = Edit {
                turns,
                flipped,
                ..whole(width, height)
            };
            let result = render(&original(), &edit, Some(&clear(width, height)), None).unwrap();
            assert_eq!(numbers(&result), expected, "{turns} turns, {flipped}");
        }
    }

    #[test]
    fn a_crop_counts_from_the_turned_picture() {
        let edit = Edit {
            turns: 1,
            crop: PixelRect {
                x: 1,
                y: 1,
                width: 1,
                height: 2,
            },
            ..whole(2, 3)
        };
        let result = render(&original(), &edit, Some(&clear(1, 2)), None).unwrap();
        assert_eq!(numbers(&result), [2, 3]);
    }

    #[test]
    fn no_original_pixel_is_left_in_a_redacted_area() {
        let edit = Edit {
            redacted: vec![PixelRect {
                x: 1,
                y: 0,
                width: 2,
                height: 1,
            }],
            ..whole(3, 2)
        };
        // Even an overlay that draws nothing there leaves only black.
        let result = render(&original(), &edit, Some(&clear(3, 2)), None).unwrap();
        assert_eq!(numbers(&result), [1, 0, 0, 4, 5, 6]);
    }

    #[test]
    fn a_picture_on_a_backdrop_keeps_its_pixels_and_loses_its_corners() {
        let edit = |radius| Edit {
            frame: Some(Frame { x: 1, y: 0, radius }),
            ..whole(3, 2)
        };
        let backdrop = picture_of(5, 4, &[90, 0, 0, 255].repeat(20));
        let render = |radius| {
            let result = render(
                &original(),
                &edit(radius),
                Some(&clear(3, 2)),
                Some(&backdrop),
            );
            numbers(&result.unwrap())
        };
        #[rustfmt::skip]
        assert_eq!(render(0.0), [
            9, 1, 2, 3, 9,
            9, 4, 5, 6, 9,
            9, 9, 9, 9, 9,
            9, 9, 9, 9, 9,
        ]);
        let round = render(1.0);
        assert_eq!(round[2], 2);
        assert_ne!(round[1], 1);
    }

    #[test]
    fn an_overlay_of_another_size_is_refused() {
        assert!(render(&original(), &whole(3, 2), Some(&clear(2, 2)), None).is_err());
    }

    #[test]
    fn the_output_scale_changes_the_size() {
        let edit = Edit {
            output_scale: 2.0,
            ..whole(3, 2)
        };
        let result = render(&original(), &edit, Some(&clear(3, 2)), None).unwrap();
        assert_eq!(result.size(), (6, 4));
    }
}
