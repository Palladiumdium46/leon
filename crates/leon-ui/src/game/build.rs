//! What of the last frame is solid (GAME-1), from what it drew, in
//! logical pixels. Pure: `scene` reads GPUI's frame into [`Prim`]s.
//!
//! - Text is solid by the line: the glyphs of one line, a word gap apart,
//!   merge into one box, so the square stands on a line, not between
//!   letters. Icons are glyphs too.
//! - Small boxes (buttons, chips, pills, selected rows, avatars, lines)
//!   are solid whole: no side over [`BIG`]; so are the boxes a view says
//!   are objects (the flow diagram's), whatever their size.
//! - Large fills (panes, cards, the message box, the window) are scenery:
//!   only their top and bottom borders, when drawn, are solid, as thin
//!   floors; their side borders are not, nor a thin upright line taller
//!   than [`TALL`] (a pane's divider, a scrollbar), so the square crosses
//!   from pane to pane and is never shut in a box.
//! - What its content mask cuts off (scrolled out, clipped) is not solid,
//!   nor the part of it a later opaque fill covers (a menu, a drawer's
//!   panel), nor anything under a scrim (a see-through fill over most of
//!   the window: a drawer's or a dialog's backdrop). While a scrim shows,
//!   things go only in the opaque panels drawn over it (`Builder::open`).

use super::rect::Rect;

/// A box with both sides longer than this is a large fill…
pub(crate) const BIG: f32 = 40.;
/// …but a see-through tinted one no taller than this is a row, solid
/// whole.
pub(crate) const ROW: f32 = 64.;
/// An upright strip this thin…
const THIN: f32 = 10.;
/// …and taller than this is a divider, a scrollbar or a handle at a
/// pane's edge, not a wall: the square runs from pane to pane.
pub(crate) const TALL: f32 = 40.;
/// Glyphs closer than this, or this share of their line's height, are
/// one line of text.
const GAP: f32 = 8.;
const GAP_SHARE: f32 = 0.8;
/// An opaque fill smaller than this hides nothing worth checking.
const COVER: f32 = 2000.;
/// A colour this opaque hides what is under it.
pub(crate) const OPAQUE: f32 = 0.95;
/// A see-through fill over this share of the window is a scrim.
const SCRIM: f32 = 0.6;
/// A visible part thinner than this is dropped.
const SLIVER: f32 = 0.5;

/// What a drawn piece is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) enum Kind {
    /// A quad: whether its background shows, whether it hides what is
    /// under it, and its visible borders' widths (top, right, bottom,
    /// left; 0 for none).
    Fill {
        shows: bool,
        opaque: bool,
        border: [f32; 4],
    },
    /// A glyph or an icon.
    Glyph,
    /// An underline.
    Line,
    /// An image.
    Image,
    /// A box a view says is a solid object, whatever its size (a flow
    /// diagram box).
    Object,
}

/// A piece of the frame: what it is, where, the area its content mask
/// lets show, and when it is drawn (higher over lower).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Prim {
    pub kind: Kind,
    pub at: Rect,
    pub clip: Rect,
    pub order: u64,
}

/// Buffers kept from one build to the next, and where things may go.
#[derive(Debug, Default)]
pub(crate) struct Builder {
    glyphs: Vec<Rect>,
    covers: Vec<(Rect, u64)>,
    pieces: Vec<Rect>,
    parts: Vec<Rect>,
    spare: Vec<Rect>,
    /// While a scrim shows, the opaque panels drawn over it: the only
    /// places a flag or a power-up may be; empty for anywhere.
    pub open: Vec<Rect>,
}

impl Builder {
    /// The solid rectangles of `prims` in a window `width` × `height`,
    /// into `out` (cleared first).
    pub(crate) fn build(&mut self, prims: &[Prim], width: f32, height: f32, out: &mut Vec<Rect>) {
        out.clear();
        self.glyphs.clear();
        self.open.clear();
        let window = Rect::new(0., 0., width, height);
        let shown = |p: &Prim| p.at.intersect(&p.clip)?.intersect(&window);
        let scrim = self.find_covers(prims, &window);
        if let Some(scrim) = scrim {
            self.open.extend(
                self.covers
                    .iter()
                    .filter(|(_, order)| *order > scrim)
                    .map(|(at, _)| *at),
            );
        }
        for p in prims {
            let Some(at) = shown(p) else { continue };
            self.pieces.clear();
            let pieces = &mut self.pieces;
            match p.kind {
                Kind::Glyph | Kind::Line | Kind::Object => pieces.push(at),
                Kind::Image if at.w.min(at.h) <= BIG => pieces.push(at),
                Kind::Image => edges(at, [1., 0., 1., 0.], &mut |r| pieces.push(r)),
                Kind::Fill {
                    shows,
                    opaque,
                    border,
                } => {
                    let bordered = border.iter().any(|w| *w > 0.);
                    if !shows && !bordered {
                        continue;
                    }
                    // A tinted row (a selected one) is an object, however
                    // wide; an opaque bar that high (a header) and a
                    // bordered card are scenery, edges aside.
                    let row = shows && !opaque && !bordered && at.h <= ROW;
                    let small = at.w.min(at.h) <= BIG || row;
                    let divider = at.w <= THIN && at.h > TALL;
                    if small && !divider {
                        pieces.push(at);
                    } else if !small {
                        edges(p.at, [border[0], 0., border[2], 0.], &mut |r| {
                            pieces.extend(r.intersect(&at));
                        });
                    }
                }
            }
            for i in 0..self.pieces.len() {
                let piece = self.pieces[i];
                visible(
                    &self.covers,
                    (piece, p.order),
                    &mut self.parts,
                    &mut self.spare,
                );
                let into = if p.kind == Kind::Glyph {
                    &mut self.glyphs
                } else {
                    &mut *out
                };
                into.extend_from_slice(&self.parts);
            }
        }
        merge_lines(&mut self.glyphs, out);
    }

    /// The fills that hide what is drawn before them, last drawn first:
    /// opaque ones, and scrims. When the last scrim is drawn, if any.
    fn find_covers(&mut self, prims: &[Prim], window: &Rect) -> Option<u64> {
        self.covers.clear();
        let mut scrim = None;
        for p in prims {
            let Kind::Fill { shows, opaque, .. } = p.kind else {
                continue;
            };
            let Some(at) = p.at.intersect(&p.clip).and_then(|a| a.intersect(window)) else {
                continue;
            };
            let area = at.w * at.h;
            if opaque && area >= COVER {
                self.covers.push((at, p.order));
            } else if shows && !opaque && area >= SCRIM * window.w * window.h {
                self.covers.push((at, p.order));
                scrim = scrim.max(Some(p.order));
            }
        }
        self.covers
            .sort_unstable_by_key(|(_, order)| std::cmp::Reverse(*order));
        scrim
    }
}

/// The parts of `rect`, drawn at `order`, that no fill of `covers` drawn
/// after it hides, into `parts` (cleared first); `spare` is scratch.
/// `covers` sorted by when they are drawn, last first.
fn visible(
    covers: &[(Rect, u64)],
    (rect, order): (Rect, u64),
    parts: &mut Vec<Rect>,
    spare: &mut Vec<Rect>,
) {
    parts.clear();
    parts.push(rect);
    for (cover, _) in covers.iter().take_while(|(_, o)| *o > order) {
        if !parts.iter().any(|r| r.overlaps(cover)) {
            continue;
        }
        spare.clear();
        for r in parts.iter() {
            subtract(r, cover, spare);
        }
        std::mem::swap(parts, spare);
        if parts.is_empty() {
            return;
        }
    }
}

/// What of `r` lies outside `cover`, as up to four rectangles, into `out`.
fn subtract(r: &Rect, cover: &Rect, out: &mut Vec<Rect>) {
    let Some(inner) = r.intersect(cover) else {
        out.push(*r);
        return;
    };
    let pieces = [
        Rect::new(r.x, r.y, r.w, inner.y - r.y),
        Rect::new(r.x, inner.bottom(), r.w, r.bottom() - inner.bottom()),
        Rect::new(r.x, inner.y, inner.x - r.x, inner.h),
        Rect::new(inner.right(), inner.y, r.right() - inner.right(), inner.h),
    ];
    out.extend(pieces.into_iter().filter(|p| p.w > SLIVER && p.h > SLIVER));
}

/// The strips of `at`'s borders that are drawn, `widths` top, right,
/// bottom, left.
fn edges(at: Rect, widths: [f32; 4], keep: &mut impl FnMut(Rect)) {
    let [top, right, bottom, left] = widths;
    if top > 0. {
        keep(Rect::new(at.x, at.y, at.w, top.max(1.)));
    }
    if bottom > 0. {
        keep(Rect::new(
            at.x,
            at.bottom() - bottom.max(1.),
            at.w,
            bottom.max(1.),
        ));
    }
    if right > 0. {
        keep(Rect::new(
            at.right() - right.max(1.),
            at.y,
            right.max(1.),
            at.h,
        ));
    }
    if left > 0. {
        keep(Rect::new(at.x, at.y, left.max(1.), at.h));
    }
}

/// Merges `glyphs` into line boxes, into `out`: first into rows, glyphs
/// whose heights overlap enough taken in order of their middles, then
/// each row cut where a gap wider than a word's is.
fn merge_lines(glyphs: &mut [Rect], out: &mut Vec<Rect>) {
    glyphs.sort_unstable_by(|a, b| (a.y + a.h / 2.).total_cmp(&(b.y + b.h / 2.)));
    let mut start = 0;
    let mut band = (f32::MIN, f32::MIN);
    for i in 0..=glyphs.len() {
        let next = glyphs.get(i).copied();
        let joins = next.is_some_and(|g| g.y.max(band.0) < g.bottom().min(band.1) - 0.4 * g.h);
        if joins {
            if let Some(g) = next {
                band = (band.0.min(g.y), band.1.max(g.bottom()));
            }
            continue;
        }
        if let Some(row) = glyphs.get_mut(start..i) {
            split_row(row, out);
        }
        start = i;
        band = next.map_or(band, |g| (g.y, g.bottom()));
    }
}

/// One row of glyphs into its runs: left to right, a new run past a gap.
fn split_row(row: &mut [Rect], out: &mut Vec<Rect>) {
    row.sort_unstable_by(|a, b| a.x.total_cmp(&b.x));
    let mut run: Option<Rect> = None;
    for g in row.iter() {
        run = Some(match run {
            Some(r) if g.x - r.right() <= GAP.max(GAP_SHARE * r.h.min(g.h)) => r.union(g),
            Some(r) => {
                out.push(r);
                *g
            }
            None => *g,
        });
    }
    out.extend(run);
}
