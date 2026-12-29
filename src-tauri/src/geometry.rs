//! Positions on screen are in points, from the top left of the main display.
//! Pictures are in pixels. Areas are converted here, and nowhere else.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Point {
    pub x: f64,
    pub y: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub struct PixelRect {
    pub x: usize,
    pub y: usize,
    pub width: usize,
    pub height: usize,
}

impl Point {
    /// The same place counted from the display's own corner. `None` if it is on
    /// another display.
    pub fn on(self, display: Rect) -> Option<Point> {
        let x = self.x - display.x;
        let y = self.y - display.y;
        let inside = x >= 0.0 && x < display.width && y >= 0.0 && y < display.height;
        inside.then_some(Point { x, y })
    }
}

impl Rect {
    /// Moves a rectangle from the whole desktop to one display's own corner. It
    /// can reach outside the display.
    pub fn relative_to(self, display: Rect) -> Rect {
        Rect {
            x: self.x - display.x,
            y: self.y - display.y,
            ..self
        }
    }

    /// The opposite of `relative_to`.
    pub fn on_desktop(self, display: Rect) -> Rect {
        Rect {
            x: self.x + display.x,
            y: self.y + display.y,
            ..self
        }
    }

    /// The width and height of a picture of the whole rectangle.
    pub fn pixel_size(self, scale: f64) -> (usize, usize) {
        let pixels = |points: f64| (points * scale).round() as usize;
        (pixels(self.width), pixels(self.height))
    }

    /// Rounds each edge to the nearest pixel and cuts off what lies outside the
    /// picture. `None` if nothing is left.
    pub fn to_pixels(self, scale: f64, picture: (usize, usize)) -> Option<PixelRect> {
        let edge = |points: f64, limit: usize| (points * scale).round().clamp(0.0, limit as f64);
        let left = edge(self.x, picture.0) as usize;
        let right = edge(self.x + self.width, picture.0) as usize;
        let top = edge(self.y, picture.1) as usize;
        let bottom = edge(self.y + self.height, picture.1) as usize;
        (right > left && bottom > top).then_some(PixelRect {
            x: left,
            y: top,
            width: right - left,
            height: bottom - top,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(x: f64, y: f64, width: f64, height: f64) -> Rect {
        Rect {
            x,
            y,
            width,
            height,
        }
    }

    fn pixels(x: usize, y: usize, width: usize, height: usize) -> Option<PixelRect> {
        Some(PixelRect {
            x,
            y,
            width,
            height,
        })
    }

    #[test]
    fn points_become_pixels() {
        let retina = (3600, 2338);
        let cases = [
            (
                "retina",
                rect(10.0, 20.0, 300.0, 200.0),
                2.0,
                retina,
                pixels(20, 40, 600, 400),
            ),
            (
                "standard",
                rect(10.0, 20.0, 300.0, 200.0),
                1.0,
                (1920, 1080),
                pixels(10, 20, 300, 200),
            ),
            (
                "half a point",
                rect(10.5, 0.0, 1.0, 1.0),
                2.0,
                retina,
                pixels(21, 0, 2, 2),
            ),
            (
                "between two pixels",
                rect(10.3, 10.2, 5.0, 5.0),
                2.0,
                retina,
                pixels(21, 20, 10, 10),
            ),
            (
                "past the right and bottom",
                rect(1790.0, 1160.0, 50.0, 50.0),
                2.0,
                retina,
                pixels(3580, 2320, 20, 18),
            ),
            (
                "past the left and top",
                rect(-5.0, -5.0, 10.0, 10.0),
                2.0,
                retina,
                pixels(0, 0, 10, 10),
            ),
            ("outside", rect(2000.0, 0.0, 10.0, 10.0), 2.0, retina, None),
            ("empty", rect(5.0, 5.0, 0.0, 10.0), 2.0, retina, None),
        ];
        for (name, area, scale, picture, expected) in cases {
            assert_eq!(area.to_pixels(scale, picture), expected, "{name}");
        }
    }

    #[test]
    fn a_display_left_of_or_above_the_main_one_has_its_own_corner() {
        let main = rect(0.0, 0.0, 1800.0, 1169.0);
        let left_and_above = rect(-1920.0, -1080.0, 1920.0, 1080.0);
        let pointer = Point {
            x: -1800.0,
            y: -900.0,
        };
        assert_eq!(pointer.on(main), None);
        assert_eq!(
            pointer.on(left_and_above),
            Some(Point { x: 120.0, y: 180.0 })
        );
    }
}
