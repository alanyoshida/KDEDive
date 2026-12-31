//! Capture with the HUD on the screen. Everything outside it is read as the
//! compositor shows it. What lies behind it is rebuilt from the windows below:
//! their own pixels, and KWin's for the frames that only KWin draws. Any doubt
//! is an error, and the caller then hides the HUD for that capture. A strip
//! around the HUD is rebuilt too, and has to look like the screen does there.

use std::collections::HashMap;

use tiny_skia::IntRect;
use x11rb::protocol::{
    composite::ConnectionExt as _,
    xproto::{
        Atom, GetGeometryReply, GetWindowAttributesReply, MapState, PixmapWrapper, WindowClass,
    },
};

use super::{composite::subtract, kwin, *};

/// More pieces than this take longer than hiding the HUD.
const PIECES: usize = 40;
/// KWin rounds the corners of a framed window, so those may show what is below.
const CORNER: i32 = 16;
/// Rows below a title bar that must match the window's own pixels.
const PROOF: u32 = 24;
/// Also rebuilt around the HUD, where the real screen can be seen.
const MARGIN: i32 = 8;
/// A window this close to another may lie in its shadow.
const SHADOW: i32 = 80;
/// Fewer pixels of a window around the HUD tell nothing about it.
const SAMPLES: usize = 256;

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

/// What can be seen in a region without the HUD.
#[derive(PartialEq)]
struct Layers {
    /// Top to bottom.
    seen: Vec<Layer>,
    /// Windows here or close by, and how many of `seen` are above each.
    near: Vec<(usize, IntRect)>,
}

impl Layers {
    /// The window whose color shows at a point, unless a shadow may fall on it.
    fn lit(&self, x: i32, y: i32) -> Option<Window> {
        let within = |r: &IntRect| contains(r, x, y);
        let top = self.seen.iter().position(|l| l.shape.iter().any(within))?;
        let shaded = self.near.iter().any(|(above, area)| {
            *above <= top && widen(*area, SHADOW).is_none_or(|r| contains(&r, x, y))
        });
        (!shaded).then(|| self.seen[top].window)
    }
}

/// The windows of the screen, top to bottom, without the HUD.
struct Stack {
    windows: Vec<(Window, GetWindowAttributesReply, GetGeometryReply)>,
    compositor: Window,
    current: Option<u32>,
    atoms: Atoms,
    /// Clients that KWin shows darker, since a dialog of theirs is open.
    dimmed: Vec<Window>,
    /// What was learned about the windows that KWin manages.
    managed: HashMap<Window, Managed>,
}

x11rb::atom_manager! {
    Atoms: AtomsCookie {
        _KDE_NET_WM_BLUR_BEHIND_REGION,
        _KDE_NET_WM_BACKGROUND_CONTRAST_REGION,
        _NET_CLIENT_LIST,
        _NET_CURRENT_DESKTOP,
        _NET_WM_DESKTOP,
        _NET_WM_STATE,
        _NET_WM_STATE_HIDDEN,
        _NET_WM_STATE_MODAL,
        _NET_WM_WINDOW_OPACITY,
        _NET_WM_WINDOW_TYPE,
        _NET_WM_WINDOW_TYPE_DESKTOP,
    }
}

#[derive(Clone, Copy)]
struct Managed {
    client: Window,
    /// Where the client is inside its frame.
    inner: IntRect,
    /// Nothing below the desktop can be seen, whatever its visual.
    desktop: bool,
}

fn contains(r: &IntRect, x: i32, y: i32) -> bool {
    (r.left()..r.right()).contains(&x) && (r.top()..r.bottom()).contains(&y)
}

fn widen(r: IntRect, by: i32) -> Option<IntRect> {
    IntRect::from_ltrb(r.left() - by, r.top() - by, r.right() + by, r.bottom() + by)
}

fn values(c: &RustConnection, window: Window, property: Atom) -> XResult<Vec<u32>> {
    let reply = c
        .get_property(false, window, property, AtomEnum::ANY, 0, 1024)?
        .reply()?;
    Ok(reply.value32().into_iter().flatten().collect())
}

/// Tell apart a window that KWin dims, fades or recolors: then hardly a pixel
/// around the HUD is as the window drew it. A video or a caret changes some.
fn recolored(samples: impl IntoIterator<Item = (Window, bool)>) -> bool {
    let mut seen: HashMap<Window, (usize, usize)> = HashMap::new();
    for (window, same) in samples {
        let (equal, total) = seen.entry(window).or_default();
        *equal += usize::from(same);
        *total += 1;
    }
    seen.values()
        .any(|&(equal, total)| total >= SAMPLES && equal * 4 < total)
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
        let dims = kwin::only_windows()?;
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
        // Rebuild a little more than the HUD covers, to compare with the screen.
        let wide: Vec<_> = regions
            .iter()
            .map(|&r| widen(r, MARGIN).and_then(|r| r.intersect(&bounds)))
            .collect::<Option<_>>()
            .ok_or("capture bounds")?;
        let mut stack = self.stack(conn, huds, dims)?;
        let plans = wide
            .iter()
            .map(|&area| self.layers(conn, &mut stack, area))
            .collect::<XResult<Vec<_>>>()?;
        let mut frames = HashMap::new();
        let rebuilt = wide
            .iter()
            .zip(&plans)
            .map(|(&area, layers)| self.rebuild(conn, area, &layers.seen, &mut frames))
            .collect::<XResult<Vec<_>>>()?;
        // KWin can take a while, so the screen itself comes last: it is what
        // tells whether an approved action still has the same target.
        let mut image = self
            .readback
            .read_drawable(conn, self.key.root, b, (b.width, b.height))?;
        let mut samples = Vec::new();
        let mut behind = Vec::new();
        for ((area, layers), pixels) in wide.iter().zip(&plans).zip(rebuilt) {
            for (i, [blue, green, red, _]) in pixels.into_iter().enumerate() {
                let x = area.x() + (i as i32 % area.width() as i32);
                let y = area.y() + (i as i32 / area.width() as i32);
                let at = ((x - b.x) as u32, (y - b.y) as u32);
                let color = [red, green, blue];
                if regions.iter().any(|r| contains(r, x, y)) {
                    behind.push((at, color));
                } else if let Some(window) = layers.lit(x, y) {
                    let shown = image.get_pixel(at.0, at.1).0;
                    let same = (0..3).all(|i| shown[i].abs_diff(color[i]) <= 8);
                    samples.push((window, same));
                }
            }
        }
        if recolored(samples) {
            return Err("KWin shows a window in other colors".into());
        }
        for ((x, y), [red, green, blue]) in behind {
            image.put_pixel(x, y, image::Rgba([red, green, blue, 255]));
        }
        // Nothing below may have moved, and the HUD may not have grown, not even
        // for a moment: the screen was read some time ago.
        let mut stack = self.stack(conn, huds, dims)?;
        for (&area, layers) in wide.iter().zip(&plans) {
            if self.layers(conn, &mut stack, area)? != *layers {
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
        if kwin::only_windows()? != dims {
            return Err("KWin started or stopped darkening windows".into());
        }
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

    fn stack(&self, c: &RustConnection, huds: &HudSnapshot, dims: bool) -> XResult<Stack> {
        let composite = self.composite.as_ref().ok_or("XComposite unavailable")?;
        let root = c.setup().roots[self.key.screen].root;
        let compositor = composite.owner(c)?;
        let atoms = Atoms::new(c)?.reply()?;
        let ours: Vec<_> = huds.windows.iter().flat_map(HudWindows::surfaces).collect();
        let mut pending = Vec::new();
        for w in c.query_tree(root)?.reply()?.children.into_iter().rev() {
            if !ours.contains(&w) {
                pending.push((w, c.get_window_attributes(w)?, c.get_geometry(w)?));
            }
        }
        let mut windows = Vec::new();
        for (w, attrs, geometry) in pending {
            let (attrs, geometry) = (attrs.reply()?, geometry.reply()?);
            if attrs.class == WindowClass::INPUT_OUTPUT && attrs.map_state == MapState::VIEWABLE {
                windows.push((w, attrs, geometry));
            }
        }
        let mut dimmed = Vec::new();
        if dims {
            for client in values(c, root, atoms._NET_CLIENT_LIST)? {
                if values(c, client, atoms._NET_WM_STATE)?.contains(&atoms._NET_WM_STATE_MODAL) {
                    dimmed.extend(values(c, client, AtomEnum::WM_TRANSIENT_FOR.into())?);
                }
            }
        }
        Ok(Stack {
            windows,
            compositor,
            dimmed,
            current: values(c, root, atoms._NET_CURRENT_DESKTOP)?
                .first()
                .copied(),
            atoms,
            managed: HashMap::new(),
        })
    }

    /// Look inside a frame of KWin. An error unless the user can see the window.
    fn managed(c: &RustConnection, stack: &mut Stack, i: usize) -> XResult<Managed> {
        let (window, _, g) = &stack.windows[i];
        if let Some(known) = stack.managed.get(window) {
            return Ok(*known);
        }
        let area = windows::window_area(g)?;
        let [wrapper] = c.query_tree(*window)?.reply()?.children[..] else {
            return Err("unknown KWin window".into());
        };
        let inner = c.get_geometry(wrapper)?.reply()?;
        let held = c.query_tree(wrapper)?.reply()?.children;
        let client = *held.last().ok_or("KWin frame without a window")?;
        let inner = IntRect::from_xywh(
            area.x() + i32::from(inner.x),
            area.y() + i32::from(inner.y),
            inner.width.into(),
            inner.height.into(),
        )
        .filter(|inner| area.contains(inner))
        .ok_or("client bounds")?;
        let atoms = &stack.atoms;
        for w in [wrapper, client] {
            if c.get_window_attributes(w)?.reply()?.map_state != MapState::VIEWABLE {
                return Err("KWin frame without a visible window".into());
            }
            // KWin reads it here, and does not repeat it on the frame.
            let opacity = values(c, w, atoms._NET_WM_WINDOW_OPACITY)?;
            if opacity.iter().any(|&o| o != u32::MAX) {
                return Err("non-opaque window property".into());
            }
        }
        // KWin can keep the windows of other desktops mapped, below the rest.
        let desktop = values(c, client, atoms._NET_WM_DESKTOP)?.first().copied();
        if values(c, client, atoms._NET_WM_STATE)?.contains(&atoms._NET_WM_STATE_HIDDEN)
            || desktop.is_some_and(|d| d != u32::MAX && Some(d) != stack.current)
        {
            return Err("hidden window behind the HUD".into());
        }
        let kind = values(c, client, atoms._NET_WM_WINDOW_TYPE)?;
        let known = Managed {
            client,
            inner,
            desktop: kind.first() == Some(&atoms._NET_WM_WINDOW_TYPE_DESKTOP),
        };
        stack.managed.insert(*window, known);
        Ok(known)
    }

    fn layers(&self, c: &RustConnection, stack: &mut Stack, region: IntRect) -> XResult<Layers> {
        let composite = self.composite.as_ref().ok_or("XComposite unavailable")?;
        let screen = &c.setup().roots[self.key.screen];
        let mut layers = Layers {
            seen: Vec::new(),
            near: Vec::new(),
        };
        let mut gaps = vec![region];
        for i in 0..stack.windows.len() {
            let (window, attrs, g) = &stack.windows[i];
            let window = *window;
            let area = windows::window_area(g)?;
            if widen(area, SHADOW).is_none_or(|r| r.intersect(&region).is_none()) {
                continue;
            }
            let shape = composite.contributing_shape(c, window, g, area, region, &gaps)?;
            if shape.is_empty() {
                layers.near.push((layers.seen.len(), area));
                continue;
            }
            let opaque = g.depth == screen.root_depth;
            if g.border_width != 0 || !opaque && !composite.has_alpha(attrs.visual) {
                return Err("unsupported X11 visual".into());
            }
            // KWin's own windows share the ID range of its selection owner.
            let ids = !c.setup().resource_id_mask;
            let managed = if (window ^ stack.compositor) & ids == 0 {
                Some(Self::managed(c, stack, i)?)
            } else {
                None
            };
            if managed.is_some_and(|m| stack.dimmed.contains(&m.client)) {
                return Err("darkened window behind the HUD".into());
            }
            // Only the compositor knows what a blurred background looks like.
            if !opaque {
                let atoms = &stack.atoms;
                for w in [window].into_iter().chain(managed.map(|m| m.client)) {
                    for effect in [
                        atoms._KDE_NET_WM_BLUR_BEHIND_REGION,
                        atoms._KDE_NET_WM_BACKGROUND_CONTRAST_REGION,
                    ] {
                        let reply = c.get_property(false, w, effect, AtomEnum::ANY, 0, 0)?;
                        if reply.reply()?.type_ != x11rb::NONE {
                            return Err("blurred window behind the HUD".into());
                        }
                    }
                }
            }
            let framed = managed
                .filter(|m| m.inner != area)
                .map(|m| (m.client, m.inner));
            match framed {
                _ if !opaque && !managed.is_some_and(|m| m.desktop) => {}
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
            layers.seen.push(Layer {
                window,
                area,
                shape,
                opaque,
                framed,
            });
            layers.near.push((layers.seen.len(), area));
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
    fn a_window_that_kwin_dims_is_told_apart_from_one_that_changes() {
        let window = |id, same: usize, total: usize| (0..total).map(move |i| (id, i < same));
        assert!(!recolored(window(1, 1000, 1000)));
        // A video covers half of it, or only a corner of it can be compared.
        assert!(!recolored(window(1, 500, 1000)));
        assert!(!recolored(window(1, 0, SAMPLES - 1)));
        // The desktop next to a dimmed window does not make up for it.
        assert!(recolored(window(1, 1000, 1000).chain(window(2, 20, 1000))));
    }

    #[test]
    fn pixels_in_the_shadow_of_a_window_above_are_not_compared() {
        let rect = |x, y, w, h| IntRect::from_xywh(x, y, w, h).unwrap();
        let layer = |window, area| Layer {
            window,
            area,
            shape: vec![area],
            opaque: true,
            framed: None,
        };
        let (above, below) = (rect(300, 0, 100, 100), rect(0, 0, 1000, 500));
        let mut layers = Layers {
            seen: vec![layer(1, above), layer(2, below)],
            near: vec![(1, above), (2, below)],
        };
        assert_eq!(layers.lit(350, 50), Some(1));
        assert_eq!(layers.lit(300 - SHADOW, 50), None);
        assert_eq!(layers.lit(300 - SHADOW - 1, 50), Some(2));
        assert_eq!(layers.lit(2000, 50), None);
        // A window outside the region still throws its shadow into it.
        layers.near.push((0, rect(0, 510, 1000, 50)));
        assert_eq!(layers.lit(10, 440), None);
        assert_eq!(layers.lit(10, 420), Some(2));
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
