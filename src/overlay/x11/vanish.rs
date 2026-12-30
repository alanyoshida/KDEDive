//! Tell when the compositor has repainted without the HUD, so a capture waits
//! for that frame and not for a fixed time. Flat areas prove nothing, since a
//! dark window underneath can have the same color. Text, icons and edges do.

use super::*;
use x11rb::protocol::xproto::{Drawable, ImageFormat};

const TILE: usize = 16;
/// Difference between the light and dark pixels of a tile worth following.
const CONTRAST: u8 = 60;
/// Blending may round a color either way.
const ROUNDING: i16 = 2;
const OPAQUE: u8 = 240;
const POLL: Duration = Duration::from_millis(4);
/// Surfaces can leave in different frames, and a flat piece cannot be told.
const ONE_MORE_FRAME: Duration = Duration::from_millis(17);

/// One mapped surface: its own pixels and the tiles seen on the screen.
pub(super) struct Trace {
    area: Rectangle,
    drawn: Vec<u8>,
    tiles: Vec<usize>,
}

fn pixels(tile: usize, width: usize, height: usize) -> impl Iterator<Item = usize> {
    let across = width.div_ceil(TILE);
    let (left, top) = (tile % across * TILE, tile / across * TILE);
    (top..(top + TILE).min(height))
        .flat_map(move |y| (left..(left + TILE).min(width)).map(move |x| (y * width + x) * 4))
}

/// Tiles whose content could not be mistaken for a plain window underneath.
fn distinct(drawn: &[u8], width: usize, height: usize) -> Vec<usize> {
    (0..width.div_ceil(TILE) * height.div_ceil(TILE))
        .filter(|&tile| {
            let (low, high) = pixels(tile, width, height)
                .filter(|&at| drawn[at + 3] >= OPAQUE)
                .map(|at| drawn[at + 1])
                .fold((u8::MAX, 0), |(low, high), v| (low.min(v), high.max(v)));
            high.saturating_sub(low) >= CONTRAST
        })
        .collect()
}

/// What lies under the almost opaque HUD can only add its share of light.
fn shows(screen: &[u8], drawn: &[u8], tile: usize, width: usize, height: usize) -> bool {
    pixels(tile, width, height)
        .filter(|&at| drawn[at + 3] >= OPAQUE)
        .all(|at| {
            let under = i16::from(u8::MAX - drawn[at + 3]);
            (0..3).all(|i| {
                let added = i16::from(screen[at + i]) - i16::from(drawn[at + i]);
                (-ROUNDING..=under + ROUNDING).contains(&added)
            })
        })
}

/// Pixels are compared as they come: 32 bits, little endian, BGR in the root.
pub(super) fn readable(c: &RustConnection, screen: usize) -> bool {
    let setup = c.setup();
    let root = &setup.roots[screen];
    setup.image_byte_order == x11rb::protocol::xproto::ImageOrder::LSB_FIRST
        && root
            .allowed_depths
            .iter()
            .flat_map(|d| &d.visuals)
            .find(|v| v.visual_id == root.root_visual)
            .is_some_and(|v| (v.red_mask, v.green_mask, v.blue_mask) == (0xff0000, 0xff00, 0xff))
}

fn read(c: &RustConnection, from: Drawable, r: Rectangle) -> XResult<Vec<u8>> {
    let data = c
        .get_image(ImageFormat::Z_PIXMAP, from, r.x, r.y, r.width, r.height, !0)?
        .reply()?
        .data;
    if data.len() != usize::from(r.width) * usize::from(r.height) * 4 {
        return Err("unexpected X11 pixel layout".into());
    }
    Ok(data)
}

impl Trace {
    /// None unless the screen already shows this surface as it was last drawn.
    /// A repaint still on its way could otherwise pass for its absence.
    pub(super) fn new(
        c: &RustConnection,
        root: Window,
        backing: Drawable,
        bounds: Rect,
    ) -> XResult<Option<Self>> {
        let area = Rectangle {
            x: bounds.x.try_into()?,
            y: bounds.y.try_into()?,
            width: bounds.width.try_into()?,
            height: bounds.height.try_into()?,
        };
        let drawn = read(c, backing, Rectangle { x: 0, y: 0, ..area })?;
        // GetImage refuses a rectangle that leaves the screen.
        let screen = read(c, root, area)?;
        let (w, h) = (area.width.into(), area.height.into());
        let all = distinct(&drawn, w, h);
        let total = all.len();
        let tiles: Vec<_> = all
            .into_iter()
            .filter(|&tile| shows(&screen, &drawn, tile, w, h))
            .collect();
        // The orb and the waveform may have moved on. Most of it has not.
        Ok(
            (tiles.len() >= 4 && tiles.len() * 4 >= total * 3).then_some(Self {
                area,
                drawn,
                tiles,
            }),
        )
    }

    fn gone(&self, c: &RustConnection, root: Window) -> XResult<bool> {
        let screen = read(c, root, self.area)?;
        let (w, h) = (self.area.width.into(), self.area.height.into());
        Ok(!self
            .tiles
            .iter()
            .any(|&tile| shows(&screen, &self.drawn, tile, w, h)))
    }
}

/// Return once no trace is left, or at `limit`, the time that is always enough.
/// A screen that cannot be read proves nothing, so it also takes the limit.
pub(super) fn wait(c: &RustConnection, root: Window, traces: &[Trace], limit: Duration) {
    let end = Instant::now() + limit;
    let gone = || {
        traces
            .iter()
            .all(|trace| trace.gone(c, root).unwrap_or(false))
    };
    while Instant::now() < end {
        std::thread::sleep(POLL);
        if gone() {
            std::thread::sleep(ONE_MORE_FRAME);
            if gone() {
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const W: usize = 48;
    const H: usize = 20;

    fn flat(value: u8) -> Vec<u8> {
        [value, value, value, 255].repeat(W * H)
    }

    /// Dark card with one light letter in the second tile. Premultiplied.
    fn card() -> Vec<u8> {
        let mut card = flat(20);
        for y in 4..10 {
            let at = (y * W + 20) * 4;
            card[at..at + 3].fill(230);
        }
        card.iter_mut().skip(3).step_by(4).for_each(|a| *a = 241);
        card
    }

    #[test]
    fn only_tiles_with_contrast_are_followed() {
        assert_eq!(distinct(&card(), W, H), [1]);
        assert!(distinct(&flat(20), W, H).is_empty());
        // Shadows and rounded corners let the desktop through.
        let mut faint = card();
        faint.iter_mut().skip(3).step_by(4).for_each(|a| *a = 90);
        assert!(distinct(&faint, W, H).is_empty());
    }

    #[test]
    fn a_dark_window_underneath_is_not_taken_for_the_card() {
        let card = card();
        let over = |light: u8| -> Vec<_> { card.iter().map(|v| v.saturating_add(light)).collect() };
        assert!(shows(&over(0), &card, 1, W, H));
        // A white window shines through as much as the card lets it.
        assert!(shows(&over(14), &card, 1, W, H));
        assert!(!shows(&over(20), &card, 1, W, H));
        assert!(!shows(&flat(20), &card, 1, W, H));
        assert!(!shows(&flat(250), &card, 1, W, H));
    }
}
