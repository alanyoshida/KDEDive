//! Capture with the HUD on the screen. Everything outside it is read as the
//! compositor shows it. What lies behind it is rebuilt from the windows below:
//! their own pixels, and KWin's for the frames that only KWin draws. Any doubt
//! is an error, and the caller then hides the HUD for that capture.

use std::collections::HashMap;

use tiny_skia::IntRect;
use x11rb::protocol::{
    composite::ConnectionExt as _,
    xproto::{MapState, PixmapWrapper, WindowClass},
};

use super::{composite::subtract, kwin, *};

/// More pieces than this take longer than hiding the HUD.
const PIECES: usize = 40;
/// KWin rounds the corners of a framed window, so those may show what is below.
const CORNER: i32 = 16;
/// Rows below a title bar that must match the window's own pixels.
const PROOF: u32 = 24;

#[derive(PartialEq)]
struct Layer {
    window: Window,
    area: IntRect,
    /// Visible parts inside the region.
    shape: Vec<IntRect>,
    opaque: bool,
    /// The client and its area, when KWin draws a frame around it.
    framed: Option<(Window, IntRect)>,
}

/// Top row first, blue, green, red and alpha, already multiplied by alpha.
struct Pixels {
    area: IntRect,
    data: Vec<u8>,
}

impl Pixels {
    fn at(&self, x: i32, y: i32) -> &[u8] {
        let column = (x - self.area.x()) as usize;
        let row = (y - self.area.y()) as usize;
        &self.data[(row * self.area.width() as usize + column) * 4..][..4]
    }
}

fn over(top: &[u8], below: &mut [u8; 4]) {
    let rest = 255 - u32::from(top[3]);
    for (below, &top) in below.iter_mut().zip(top) {
        *below = (u32::from(top) + (u32::from(*below) * rest + 127) / 255).min(255) as u8;
    }
}

/// How much of the rows under the title bar KWin and the window agree on.
fn agrees(own: &Pixels, framed: &Pixels) -> bool {
    let a = own.area;
    let total = a.width() as usize * a.height() as usize;
    let same = (a.top()..a.bottom())
        .flat_map(|y| (a.left()..a.right()).map(move |x| (x, y)))
        .filter(|&(x, y)| {
            let (own, framed) = (own.at(x, y), framed.at(x, y));
            (0..3).all(|i| own[i].abs_diff(framed[i]) <= 3)
        })
        .count();
    same * 10 >= total * 9
}

fn read(c: &RustConnection, from: Drawable, at: IntRect, area: IntRect) -> XResult<Pixels> {
    let mut data = c
        .get_image(
            ImageFormat::Z_PIXMAP,
            from,
            (area.x() - at.x()).try_into()?,
            (area.y() - at.y()).try_into()?,
            area.width().try_into()?,
            area.height().try_into()?,
            !0,
        )?
        .reply()?;
    if data.data.len() != area.width() as usize * area.height() as usize * 4 {
        return Err("window pixel layout".into());
    }
    if data.depth != 32 {
        data.data
            .iter_mut()
            .skip(3)
            .step_by(4)
            .for_each(|a| *a = 255);
    }
    Ok(Pixels {
        area,
        data: data.data,
    })
}

fn rect(r: Rect) -> XResult<IntRect> {
    IntRect::from_xywh(r.x, r.y, r.width, r.height).ok_or_else(|| "capture bounds".into())
}

impl Capture {
    pub(super) fn behind(
        &mut self,
        conn: &Arc<RustConnection>,
        huds: &HudSnapshot,
        b: Rect,
        output: (u32, u32),
    ) -> XResult<RgbaImage> {
        if self.gnome_wayland || !kwin::available() || !self.plain_pixels(conn) {
            return Err("windows behind the HUD unavailable".into());
        }
        kwin::only_windows()?;
        let bounds = rect(b)?;
        let mut regions = Vec::new();
        let mut covers = Vec::new();
        for hud in huds.windows.iter().filter(|h| h.visible) {
            let known = hud.cover.as_ref().ok_or("HUD not drawn yet")?;
            let cover = known.seen();
            for area in cover.areas() {
                regions.extend(rect(area)?.intersect(&bounds));
            }
            covers.push((hud.id, known.grown, cover));
        }
        if regions.len() > PIECES {
            return Err("the HUD is in too many places".into());
        }
        let plans = regions
            .iter()
            .map(|&region| self.layers(conn, huds, region))
            .collect::<XResult<Vec<_>>>()?;
        let mut image = self
            .readback
            .read_drawable(conn, self.key.root, b, (b.width, b.height))?;
        let mut frames = HashMap::new();
        for (&region, layers) in regions.iter().zip(&plans) {
            for (i, pixel) in self
                .rebuild(conn, region, layers, &mut frames)?
                .into_iter()
                .enumerate()
            {
                let x = region.x() - b.x + (i as i32 % region.width() as i32);
                let y = region.y() - b.y + (i as i32 / region.width() as i32);
                let [blue, green, red, _] = pixel;
                image.put_pixel(x as u32, y as u32, image::Rgba([red, green, blue, 255]));
            }
        }
        // Nothing below may have moved, and the HUD may not have grown, not even
        // for a moment: the screen was read some time ago.
        for (&region, layers) in regions.iter().zip(&plans) {
            if self.layers(conn, huds, region)? != *layers {
                return Err("windows behind the HUD changed during capture".into());
            }
        }
        let inside = |hud: &HudWindows| {
            let cover = covers.iter().find(|(id, ..)| *id == hud.id);
            matches!((cover, &hud.cover), (Some((_, grown, old)), Some(now))
                if now.grown == *grown && now.now.within(old))
        };
        let now = self.key.huds();
        if !now.windows.iter().filter(|h| h.visible).all(inside) {
            return Err("HUD moved during capture".into());
        }
        kwin::only_windows()?;
        if output == (b.width, b.height) {
            return Ok(image);
        }
        Ok(image::imageops::resize(
            &image,
            output.0,
            output.1,
            image::imageops::FilterType::Triangle,
        ))
    }

    fn plain_pixels(&self, conn: &RustConnection) -> bool {
        let v = self.readback.visual;
        self.readback.format.bits_per_pixel == 32
            && conn.setup().image_byte_order == ImageOrder::LSB_FIRST
            && (v.red_mask, v.green_mask, v.blue_mask) == (0xff0000, 0xff00, 0xff)
    }

    /// Windows that can be seen in the region without the HUD, top to bottom.
    fn layers(
        &self,
        c: &RustConnection,
        huds: &HudSnapshot,
        region: IntRect,
    ) -> XResult<Vec<Layer>> {
        let composite = self.composite.as_ref().ok_or("XComposite unavailable")?;
        let screen = &c.setup().roots[self.key.screen];
        let compositor = composite.owner(c)?;
        let blur = c
            .intern_atom(false, b"_KDE_NET_WM_BLUR_BEHIND_REGION")?
            .reply()?
            .atom;
        let blurred = |window| -> XResult<bool> {
            let reply = c.get_property(false, window, blur, AtomEnum::ANY, 0, 0)?;
            Ok(reply.reply()?.type_ != x11rb::NONE)
        };
        let ours: Vec<_> = huds.windows.iter().flat_map(HudWindows::surfaces).collect();
        let mut pending = Vec::new();
        for w in c
            .query_tree(screen.root)?
            .reply()?
            .children
            .into_iter()
            .rev()
        {
            if !ours.contains(&w) {
                pending.push((w, c.get_window_attributes(w)?, c.get_geometry(w)?));
            }
        }
        let mut layers = Vec::new();
        let mut gaps = vec![region];
        for (window, attrs, geometry) in pending {
            let attrs = attrs.reply()?;
            if attrs.class != WindowClass::INPUT_OUTPUT || attrs.map_state != MapState::VIEWABLE {
                continue;
            }
            let g = geometry.reply()?;
            let area = windows::window_area(&g)?;
            let shape = composite.contributing_shape(c, window, &g, area, region, &gaps)?;
            if shape.is_empty() {
                continue;
            }
            let opaque = g.depth == screen.root_depth;
            if g.border_width != 0 || !opaque && !composite.has_alpha(attrs.visual) {
                return Err("unsupported X11 visual".into());
            }
            // KWin's own windows share the ID range of its selection owner.
            let mut client = window;
            let mut framed = None;
            if (window ^ compositor) & !c.setup().resource_id_mask == 0 {
                let [wrapper] = c.query_tree(window)?.reply()?.children[..] else {
                    return Err("unknown KWin window".into());
                };
                let inner = c.get_geometry(wrapper)?.reply()?;
                let held = c.query_tree(wrapper)?.reply()?.children;
                client = *held.last().ok_or("KWin frame without a window")?;
                let inner = IntRect::from_xywh(
                    area.x() + i32::from(inner.x),
                    area.y() + i32::from(inner.y),
                    inner.width.into(),
                    inner.height.into(),
                )
                .ok_or("client bounds")?;
                framed = (inner != area).then_some((client, inner));
            }
            // Only the compositor knows what a blurred background looks like.
            if !opaque && (blurred(window)? || blurred(client)?) {
                return Err("blurred window behind the HUD".into());
            }
            match framed {
                _ if !opaque => {}
                None => shape.iter().for_each(|&r| subtract(&mut gaps, r)),
                Some((_, inner)) => {
                    let solid = IntRect::from_ltrb(
                        inner.left() + CORNER,
                        inner.top(),
                        inner.right() - CORNER,
                        inner.bottom() - CORNER,
                    );
                    if let Some(solid) = solid {
                        subtract(&mut gaps, solid);
                    }
                }
            }
            layers.push(Layer {
                window,
                area,
                shape,
                opaque,
                framed,
            });
            if gaps.is_empty() {
                return Ok(layers);
            }
        }
        Err("nothing opaque behind the HUD".into())
    }

    fn rebuild(
        &self,
        c: &RustConnection,
        region: IntRect,
        layers: &[Layer],
        frames: &mut HashMap<Window, Pixels>,
    ) -> XResult<Vec<[u8; 4]>> {
        let mut out = vec![[0, 0, 0, 255]; region.width() as usize * region.height() as usize];
        for layer in layers.iter().rev() {
            let name = c.generate_id()?;
            c.composite_name_window_pixmap(layer.window, name)?
                .check()?;
            let named = PixmapWrapper::for_pixmap(c, name);
            let g = c.get_geometry(name)?.reply()?;
            if (u32::from(g.width), u32::from(g.height))
                != (layer.area.width(), layer.area.height())
            {
                return Err("redirected window changed size".into());
            }
            if let Some((client, inner)) = layer.framed
                && !frames.contains_key(&layer.window)
            {
                let (width, height, data) =
                    kwin::window(client, (layer.area.width(), layer.area.height()))?;
                if (width, height) != (layer.area.width(), layer.area.height()) {
                    return Err("KWin drew another window size".into());
                }
                let frame = Pixels {
                    area: layer.area,
                    data,
                };
                // The same window on this same display, and not an old image.
                let height = inner.height().min(PROOF);
                let proof = IntRect::from_xywh(inner.x(), inner.y(), inner.width(), height)
                    .ok_or("client bounds")?;
                if layer.opaque && !agrees(&read(c, named.pixmap(), layer.area, proof)?, &frame) {
                    return Err("KWin drew another window".into());
                }
                frames.insert(layer.window, frame);
            }
            let frame = frames.get(&layer.window);
            for &part in &layer.shape {
                let own;
                let pixels = match frame {
                    Some(frame) => frame,
                    None => {
                        own = read(c, named.pixmap(), layer.area, part)?;
                        &own
                    }
                };
                for y in part.top()..part.bottom() {
                    for x in part.left()..part.right() {
                        let row = (y - region.y()) as usize * region.width() as usize;
                        let below = &mut out[row + (x - region.x()) as usize];
                        over(pixels.at(x, y), below);
                    }
                }
            }
        }
        Ok(out)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strip(values: &[[u8; 4]]) -> Pixels {
        Pixels {
            area: IntRect::from_xywh(5, 7, values.len() as u32, 1).unwrap(),
            data: values.concat(),
        }
    }

    #[test]
    fn a_translucent_window_keeps_what_is_below_it() {
        let mut below = [200, 100, 0, 255];
        over(&[0, 0, 0, 0], &mut below);
        assert_eq!(below, [200, 100, 0, 255]);
        over(&[50, 50, 50, 128], &mut below);
        assert_eq!(below, [150, 100, 50, 255]);
        over(&[1, 2, 3, 255], &mut below);
        assert_eq!(below, [1, 2, 3, 255]);
    }

    #[test]
    fn another_window_is_not_taken_for_this_one() {
        let own = strip(&[[10, 20, 30, 255]; 20]);
        let mut close = [[11, 20, 29, 255]; 20];
        assert!(agrees(&own, &strip(&close)));
        // A caret may blink between the two images. A text may not differ.
        close[0] = [0, 0, 0, 255];
        assert!(agrees(&own, &strip(&close)));
        close[..5].fill([0, 0, 0, 255]);
        assert!(!agrees(&own, &strip(&close)));
        assert_eq!(own.at(6, 7), [10, 20, 30, 255]);
    }
}
