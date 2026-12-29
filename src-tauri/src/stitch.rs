//! Joins pictures of an area that scrolls into one long picture.
//!
//! Two pictures are compared by rows. Each row is cut into columns, and each
//! column gets a hash of its pixels. The right shift is the one at which almost
//! all rows match. If two shifts fit equally well, neither is used.

use crate::picture::Pixels;

const COLUMNS: usize = 16;
/// Columns can differ where a page has a cursor, an animation, or a hover color.
const GOOD: f64 = 0.8;
/// How much better the best shift must be than any other.
const MARGIN: f64 = 0.02;
/// Pictures that match this well in place did not scroll.
const STILL: f64 = 0.95;
/// Fewer matches than this can be chance.
const MIN_MATCHES: u32 = 48;
/// The part of the height at the top and bottom that is not compared. A header
/// that lets the page shine through changes, so it cannot be found by its pixels.
const EDGE: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Axis {
    Down,
    Right,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Step {
    /// The area did not scroll.
    Still,
    Moved,
    /// It is not clear how far the area scrolled. The joined picture stays as it
    /// was, and a later picture can continue it.
    Lost,
    /// The joined picture has the longest allowed size.
    Full,
}

/// Finds out by itself whether the area scrolls down or to the right.
pub enum Joiner {
    Undecided { down: Strip, right: Strip },
    Decided(Axis, Strip),
}

impl Joiner {
    /// `scrollbar` is its width in pixels. It moves on its own, so it is not
    /// compared.
    pub fn new(first: Pixels, scrollbar: usize, limit: usize) -> Self {
        Joiner::Undecided {
            right: Strip::new(first.transposed(), scrollbar, limit),
            down: Strip::new(first, scrollbar, limit),
        }
    }

    pub fn add(&mut self, picture: &Pixels) -> Step {
        let (down, right) = match self {
            Joiner::Decided(Axis::Down, strip) => return strip.add(picture),
            Joiner::Decided(Axis::Right, strip) => return strip.add(&picture.transposed()),
            Joiner::Undecided { down, right } => (down, right),
        };
        let step = down.add(picture);
        if step == Step::Still {
            return step;
        }
        if step != Step::Lost {
            *self = Joiner::Decided(Axis::Down, std::mem::take(down));
            return step;
        }
        let step = right.add(&picture.transposed());
        if step != Step::Still && step != Step::Lost {
            *self = Joiner::Decided(Axis::Right, std::mem::take(right));
            return step;
        }
        Step::Lost
    }

    pub fn axis(&self) -> Axis {
        match self {
            Joiner::Undecided { .. } => Axis::Down,
            Joiner::Decided(axis, _) => *axis,
        }
    }

    pub fn size(&self) -> (usize, usize) {
        match self {
            Joiner::Undecided { down: strip, .. } | Joiner::Decided(Axis::Down, strip) => {
                (strip.width, strip.length())
            }
            Joiner::Decided(Axis::Right, strip) => (strip.length(), strip.width),
        }
    }

    /// The part that was joined last, as large as the area.
    pub fn end(&self) -> Pixels {
        match self {
            Joiner::Undecided { down: strip, .. } | Joiner::Decided(Axis::Down, strip) => {
                strip.end()
            }
            Joiner::Decided(Axis::Right, strip) => strip.end().transposed(),
        }
    }

    pub fn into_pixels(self) -> Pixels {
        match self {
            Joiner::Undecided { down: strip, .. } | Joiner::Decided(Axis::Down, strip) => {
                strip.into_pixels()
            }
            Joiner::Decided(Axis::Right, strip) => strip.into_pixels().transposed(),
        }
    }
}

/// A picture that grows down.
#[derive(Default)]
pub struct Strip {
    width: usize,
    /// The height of the area.
    height: usize,
    bytes: Vec<u8>,
    /// Where the last picture starts. It is negative above the first one.
    position: isize,
    last: Marks,
    scrollbar: usize,
    limit: usize,
}

impl Strip {
    fn new(first: Pixels, scrollbar: usize, limit: usize) -> Self {
        Strip {
            width: first.width,
            height: first.height,
            position: 0,
            last: Marks::of(&first, scrollbar),
            bytes: first.bytes,
            scrollbar,
            limit,
        }
    }

    fn length(&self) -> usize {
        self.bytes.len() / (self.width * 4)
    }

    fn add(&mut self, picture: &Pixels) -> Step {
        let marks = Marks::of(picture, self.scrollbar);
        let Some(shift) = find_shift(&self.last, &marks) else {
            return Step::Lost;
        };
        if shift.rows == 0 {
            return Step::Still;
        }
        self.last = marks;
        self.position += shift.rows;
        let length = self.length();
        // The rows of this picture that are joined already, without a footer.
        let known = length as isize - self.position - shift.footer as isize;
        if self.position + self.height as isize <= length as isize {
            return Step::Moved;
        }
        // The seam is halfway, as far as possible from a header and a footer.
        let seam = (shift.header + known.max(0) as usize) / 2;
        let stride = self.width * 4;
        self.bytes
            .truncate((self.position + seam as isize) as usize * stride);
        self.bytes
            .extend_from_slice(&picture.bytes[seam * stride..]);
        if self.length() < self.limit {
            return Step::Moved;
        }
        self.bytes.truncate(self.limit * stride);
        Step::Full
    }

    fn end(&self) -> Pixels {
        let start = self.length() - self.height.min(self.length());
        Pixels {
            width: self.width,
            height: self.length() - start,
            bytes: self.bytes[start * self.width * 4..].to_vec(),
        }
    }

    fn into_pixels(self) -> Pixels {
        Pixels {
            width: self.width,
            height: self.length(),
            bytes: self.bytes,
        }
    }
}

/// What two pictures are compared by.
#[derive(Default)]
struct Marks {
    rows: Vec<[u64; COLUMNS]>,
    /// One bit for each column that differs from the row above. The others say
    /// nothing about the position, such as empty space and vertical lines.
    changes: Vec<u16>,
}

impl Marks {
    fn of(picture: &Pixels, scrollbar: usize) -> Marks {
        let compared = picture.width.saturating_sub(scrollbar).max(1);
        let column = compared.div_ceil(COLUMNS) * 4;
        let rows: Vec<_> = picture
            .bytes
            .chunks_exact(picture.width * 4)
            .map(|row| hashes_of(&row[..compared * 4], column))
            .collect();
        let changes = std::iter::once(0)
            .chain(rows.windows(2).map(|pair| !same(&pair[0], &pair[1])))
            .collect();
        Marks { rows, changes }
    }
}

/// One hash for each `column` bytes of a row.
fn hashes_of(row: &[u8], column: usize) -> [u64; COLUMNS] {
    let mut hashes = [0; COLUMNS];
    for (hash, pixels) in hashes.iter_mut().zip(row.chunks(column)) {
        *hash = hash_of(pixels);
    }
    hashes
}

fn hash_of(pixels: &[u8]) -> u64 {
    let (pixels, _) = pixels.as_chunks::<4>();
    let mut hash: u64 = 0;
    for pixel in pixels {
        let value = u64::from(u32::from_ne_bytes(*pixel));
        hash = (hash.rotate_left(5) ^ value).wrapping_mul(0x517c_c1b7_2722_0a95);
    }
    hash
}

/// One bit for each column that is the same.
fn same(a: &[u64; COLUMNS], b: &[u64; COLUMNS]) -> u16 {
    let mut bits = 0;
    for column in 0..COLUMNS {
        bits |= u16::from(a[column] == b[column]) << column;
    }
    bits
}

struct Shift {
    /// How far the content moved up.
    rows: isize,
    /// Rows at the top and bottom that can be fixed in place.
    header: usize,
    footer: usize,
}

impl Shift {
    const NONE: Shift = Shift {
        rows: 0,
        header: 0,
        footer: 0,
    };
}

/// `None` if it is not clear.
fn find_shift(old: &Marks, new: &Marks) -> Option<Shift> {
    let height = new.rows.len();
    let in_place: Vec<u16> = (0..height)
        .map(|row| same(&old.rows[row], &new.rows[row]))
        .collect();
    if in_place.iter().all(|same| *same == u16::MAX) {
        return Some(Shift::NONE);
    }
    let whole = compare(old, new, 0, 0..height, u16::MAX);
    let looks_still = whole.matched >= MIN_MATCHES && whole.share() >= STILL;
    let (header, footer, moving) = if looks_still {
        (0, 0, u16::MAX)
    } else {
        // A column that is the same in every row does not scroll, such as a
        // sidebar.
        let fixed = in_place.iter().fold(u16::MAX, |all, same| all & same);
        (header(new, &in_place), footer(new, &in_place), !fixed)
    };
    let header = header.max(height / EDGE);
    let footer = footer.max(height / EDGE);
    let bottom = height.saturating_sub(footer);
    let content = bottom.checked_sub(header)?;

    let reach = (content - content.div_ceil(6)) as isize;
    let shares: Vec<(isize, f64)> = (-reach..=reach)
        .filter_map(|rows| {
            let from = header.saturating_add_signed(-rows).max(header);
            let to = bottom.saturating_add_signed(-rows).min(bottom);
            let found = compare(old, new, rows, from..to, moving);
            (found.matched >= MIN_MATCHES).then(|| (rows, found.share()))
        })
        .collect();
    let best_of = |a: (isize, f64), b: (isize, f64)| if b.1 > a.1 { b } else { a };
    let (rows, share) = shares.iter().copied().fold((0, 0.0), best_of);
    let others = shares.iter().copied().filter(|other| other.0 != rows);
    let (_, second) = others.fold((0, 0.0), best_of);
    if share >= GOOD && share - second >= MARGIN {
        return Some(Shift {
            rows,
            header,
            footer,
        });
    }
    // Lines that are almost the same can also look still after they moved. Then
    // another shift fits better.
    (looks_still && share <= whole.share()).then_some(Shift::NONE)
}

/// The rows at the top that stay in place, up to the last one that is not empty.
/// Empty rows look fixed even if they scroll.
fn header(picture: &Marks, in_place: &[u16]) -> usize {
    let fixed = in_place.iter().take_while(|same| **same == u16::MAX);
    let last = picture.changes[..fixed.count()]
        .iter()
        .rposition(|changes| *changes != 0);
    last.map_or(0, |row| row + 1)
}

/// The same for the rows at the bottom.
fn footer(picture: &Marks, in_place: &[u16]) -> usize {
    let fixed = in_place.iter().rev().take_while(|same| **same == u16::MAX);
    let start = in_place.len() - fixed.count();
    // The first row that differs from the one below it.
    let first = picture.changes[start..]
        .iter()
        .skip(1)
        .position(|changes| *changes != 0);
    first.map_or(0, |row| in_place.len() - start - row)
}

struct Comparison {
    matched: u32,
    total: u32,
}

impl Comparison {
    fn share(&self) -> f64 {
        f64::from(self.matched) / f64::from(self.total.max(1))
    }
}

/// Compares these rows of `new` with the rows of `old` that are `shift` lower.
fn compare(
    old: &Marks,
    new: &Marks,
    shift: isize,
    rows: std::ops::Range<usize>,
    columns: u16,
) -> Comparison {
    let mut found = Comparison {
        matched: 0,
        total: 0,
    };
    for row in rows {
        let before = row.wrapping_add_signed(shift);
        let changes = (old.changes[before] | new.changes[row]) & columns;
        if changes == 0 {
            continue;
        }
        found.total += changes.count_ones();
        found.matched += (same(&old.rows[before], &new.rows[row]) & changes).count_ones();
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIDTH: usize = 160;
    const VIEW: usize = 240;
    const SCROLLBAR: usize = 8;
    const LINE: usize = 16;

    fn noise(seed: usize) -> u8 {
        let mixed = (seed as u64 + 1).wrapping_mul(0x9e37_79b9_7f4a_7c15);
        (mixed ^ (mixed >> 29))
            .wrapping_mul(0xbf58_476d_1ce4_e5b9)
            .to_be_bytes()[2]
    }

    fn picture(height: usize, color: impl Fn(usize, usize) -> u8) -> Pixels {
        let pixels = (0..height).flat_map(|y| (0..WIDTH).map(move |x| (x, y)));
        Pixels {
            width: WIDTH,
            height,
            bytes: pixels
                .flat_map(|(x, y)| [color(x, y), color(x, y), color(x, y), 255])
                .collect(),
        }
    }

    /// Lines of text: ten rows of letters and six empty rows. `letters` gives
    /// the number that decides what a line says.
    fn page(height: usize, letters: impl Fn(usize) -> usize) -> Pixels {
        picture(height, |x, y| {
            if y % LINE >= 10 || x >= WIDTH - SCROLLBAR - 20 {
                return 250;
            }
            let ink = noise(letters(y / LINE) * 100_000 + (y % LINE) * 1000 + x / 3);
            if ink < 110 {
                20
            } else {
                250
            }
        })
    }

    fn text(height: usize) -> Pixels {
        page(height, |line| line)
    }

    fn part(page: &Pixels, from: usize, rows: usize) -> Pixels {
        let stride = page.width * 4;
        Pixels {
            width: page.width,
            height: rows,
            bytes: page.bytes[from * stride..(from + rows) * stride].to_vec(),
        }
    }

    fn below(parts: &[&Pixels]) -> Pixels {
        Pixels {
            width: WIDTH,
            height: parts.iter().map(|part| part.height).sum(),
            bytes: parts.iter().flat_map(|part| part.bytes.clone()).collect(),
        }
    }

    fn join(limit: usize, views: impl IntoIterator<Item = Pixels>) -> (Joiner, Vec<Step>) {
        let mut views = views.into_iter();
        let mut joiner = Joiner::new(views.next().unwrap(), SCROLLBAR, limit);
        let steps = views.map(|view| joiner.add(&view)).collect();
        (joiner, steps)
    }

    fn assert_same(joined: Pixels, expected: &Pixels) {
        assert_eq!(
            (joined.width, joined.height),
            (expected.width, expected.height)
        );
        assert!(joined.bytes == expected.bytes, "the pixels differ");
    }

    #[test]
    fn text_becomes_the_whole_page_also_after_scrolling_back() {
        let page = text(1000);
        let places = [0, 1, 90, 90, 40, 150, 263, 380, 300];
        let (joiner, steps) = join(9999, places.map(|from| part(&page, from, VIEW)));
        assert_eq!(steps[2], Step::Still);
        assert!(!steps.contains(&Step::Lost), "{steps:?}");
        assert_same(joiner.into_pixels(), &part(&page, 0, 380 + VIEW));
    }

    #[test]
    fn rows_that_repeat_are_not_guessed() {
        let same = page(1000, |_| 7);
        let (joiner, steps) = join(9999, [0, 40].map(|from| part(&same, from, VIEW)));
        assert_eq!(steps, [Step::Lost]);
        assert_eq!(joiner.size(), (WIDTH, VIEW));

        // One line in four is different, which is enough.
        let mixed = page(1000, |line| if line % 4 == 0 { line } else { 7 });
        let (joiner, _) = join(9999, [0, 40, 100].map(|from| part(&mixed, from, VIEW)));
        assert_same(joiner.into_pixels(), &part(&mixed, 0, 100 + VIEW));
    }

    #[test]
    fn lines_that_are_almost_the_same_are_not_guessed() {
        let mut page = page(1000, |_| 7);
        for line in 0..1000 / LINE {
            page.bytes[(line * LINE + 5) * WIDTH * 4..][..12].fill(noise(line));
        }
        // 144 is the last whole line that is compared, so the best is found last.
        let (_, steps) = join(9999, [0, 144].map(|from| part(&page, from, VIEW)));
        assert_eq!(steps, [Step::Lost]);
    }

    #[test]
    fn a_small_mark_on_an_empty_page_is_enough_and_one_line_is_not() {
        let steps = |mark: std::ops::Range<usize>, to: usize| {
            let page = picture(1000, |x, y| {
                if mark.contains(&y) {
                    noise((y - mark.start) * 1000 + x / 3)
                } else {
                    250
                }
            });
            join(9999, [0, to].map(|from| part(&page, from, 2 * VIEW))).1
        };
        assert_eq!(steps(170..173, 110), [Step::Moved]);
        assert_eq!(steps(403..406, 110), [Step::Moved]);
        assert_eq!(steps(300..301, 40), [Step::Lost]);
    }

    #[test]
    fn a_view_that_changed_too_much_is_not_joined() {
        let page = text(1000);
        let mut changed = part(&page, 40, VIEW);
        let other = part(&page, 700, 80);
        changed.bytes[80 * WIDTH * 4..][..other.bytes.len()].copy_from_slice(&other.bytes);
        let (_, steps) = join(9999, [part(&page, 0, VIEW), changed]);
        assert_eq!(steps, [Step::Lost]);
    }

    /// The scroll bar is as gray as `value`.
    fn with_scrollbar(mut picture: Pixels, value: u8) -> Pixels {
        for row in picture.bytes.chunks_mut(WIDTH * 4) {
            row[(WIDTH - SCROLLBAR) * 4..].fill(value);
        }
        picture
    }

    #[test]
    fn a_fixed_header_and_footer_appear_once() {
        const BAR: usize = VIEW / 3;

        let page = text(1000);
        let bar = |seed| picture(BAR, move |x, y| noise(seed + y * 500 + x));
        let (header, footer) = (bar(1_000_000), bar(2_000_000));
        // The scroll bar fades, also next to the header and the footer.
        let views = [0, 30, 60, 90].map(|from| {
            let content = part(&page, from, BAR);
            with_scrollbar(below(&[&header, &content, &footer]), from as u8)
        });
        let (joiner, _) = join(9999, views);
        let content = part(&page, 0, 90 + BAR);
        assert_same(
            with_scrollbar(joiner.into_pixels(), 0),
            &with_scrollbar(below(&[&header, &content, &footer]), 0),
        );
    }

    #[test]
    fn bars_that_the_page_shines_through_appear_once() {
        const BAR: usize = 40;

        let page = text(1000);
        let view = |from: usize| {
            let mut view = part(&page, from, VIEW);
            for (row, pixels) in view.bytes.chunks_mut(WIDTH * 4).enumerate() {
                if !(BAR..VIEW - BAR).contains(&row) {
                    pixels
                        .iter_mut()
                        .for_each(|value| *value = *value / 4 + 100);
                }
            }
            view
        };
        let (joiner, _) = join(9999, [0, 50, 110].map(view));
        let expected = below(&[
            &part(&view(0), 0, BAR),
            &part(&page, BAR, 110 + VIEW - 2 * BAR),
            &part(&view(110), VIEW - BAR, BAR),
        ]);
        assert_same(joiner.into_pixels(), &expected);
    }

    #[test]
    fn a_sidebar_can_stay_in_place() {
        let page = text(1000);
        let view = |from: usize| {
            let mut view = part(&page, from, VIEW);
            for (row, pixels) in view.bytes.chunks_mut(WIDTH * 4).enumerate() {
                for (x, pixel) in pixels[..60 * 4].chunks_mut(4).enumerate() {
                    pixel[..3].fill(noise(row * 900 + x));
                }
            }
            view
        };
        let (joiner, steps) = join(9999, [0, 60, 120].map(view));
        assert_eq!(steps, [Step::Moved, Step::Moved]);
        assert_eq!(joiner.size(), (WIDTH, 120 + VIEW));
    }

    #[test]
    fn without_overlap_the_good_part_stays_and_can_go_on() {
        let page = text(1000);
        let (mut joiner, steps) = join(9999, [0, 80, 600].map(|from| part(&page, from, VIEW)));
        assert_eq!(steps, [Step::Moved, Step::Lost]);
        assert_same(joiner.end(), &part(&page, 80, VIEW));
        assert_eq!(joiner.add(&part(&page, 150, VIEW)), Step::Moved);
        assert_same(joiner.into_pixels(), &part(&page, 0, 150 + VIEW));
    }

    #[test]
    fn a_wide_page_joins_to_the_right() {
        let page = text(1000);
        let places = [0, 70, 160];
        let (joiner, steps) = join(
            9999,
            places.map(|from| part(&page, from, VIEW).transposed()),
        );
        assert_eq!(steps, [Step::Moved, Step::Moved]);
        assert_eq!(joiner.axis(), Axis::Right);
        assert_eq!(joiner.size(), (160 + VIEW, WIDTH));
        assert_same(
            joiner.into_pixels(),
            &part(&page, 0, 160 + VIEW).transposed(),
        );
    }

    #[test]
    fn a_blinking_cursor_does_not_matter() {
        let page = text(1000);
        let mut blinking = part(&page, 0, VIEW);
        for row in 100..110 {
            blinking.bytes[row * WIDTH * 4 + 80..][..8].fill(0);
        }
        let mut moved = part(&page, 90, VIEW);
        moved.bytes[50 * WIDTH * 4 + 80..][..8].fill(0);
        let (_, steps) = join(9999, [part(&page, 0, VIEW), blinking, moved]);
        assert_eq!(steps, [Step::Still, Step::Moved]);
    }

    #[test]
    fn the_picture_stops_at_the_limit() {
        let page = text(1000);
        let (joiner, steps) = join(300, [0, 50, 100].map(|from| part(&page, from, VIEW)));
        assert_eq!(steps, [Step::Moved, Step::Full]);
        assert_same(joiner.into_pixels(), &part(&page, 0, 300));
    }
}
