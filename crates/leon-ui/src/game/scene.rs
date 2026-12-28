//! Reads GPUI's last frame (GAME-1, decision I37): `Window::rendered_scene`,
//! public in the vendored `gpui-pre`, into the plain pieces `build` turns
//! into ground. Paths are not read: GPUI keeps their bounds private, so
//! the flow diagram's arrows and the loader are not ground, and the game
//! draws all its pieces as paths to stay out of it; its words (the count's
//! line, "+1") are left out by their areas. Shadows, surfaces and native
//! views are not solid, nor anything painted under half opaque (large
//! washes, scrims aside) but tinted rows, pills and chips, nor a faded
//! arrow's label (the flow view tells where they are).

use gpui::{Bounds, ContentMask, ScaledPixels, Scene};

use super::build::{Kind, OPAQUE, Prim};
use super::rect::Rect;

/// A see-through tinted fill, unbordered, no taller than this at 100 %
/// is a row (a selected one): an object, solid whole however wide.
pub(crate) const ROW: f32 = 64.;
/// A fill or a glyph fainter than this is not ground…
const SHOWS: f32 = 0.5;
/// …but a row, a pill or a chip (no taller than `ROW`) tinted this much
/// is: a selected row, a "To review" tag.
const TINT_SHOWS: f32 = 0.1;
/// …nor a border fainter than this: a card's half-strong edge still is,
/// a faded arrow's label (a fifth strong) is not.
const EDGE_SHOWS: f32 = 0.3;

/// What a view tells the game about what it draws (GAME-1): the flow
/// diagram's area in the window, and its boxes there, solid objects
/// whatever their size, from the diagram's own layout, not from the
/// frame's quads. The cached workspace draws after the game in a frame, so
/// what it told last is what the frame the game reads shows. The game's card is one solid block too, whatever it shows inside. Each
/// box has an id, the same from frame to frame, so the game follows it
/// however far it moves.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Shapes {
    pub area: Option<Rect>,
    pub boxes: Vec<(u64, Rect)>,
    pub card: Option<Rect>,
    /// Where faded arrows have their labels: nothing there counts.
    pub labels: Vec<Rect>,
    /// The app's zoom (1 at 100 %): rows grow with it.
    pub zoom: f32,
}

impl Default for Shapes {
    fn default() -> Self {
        Self {
            area: None,
            boxes: Vec::new(),
            card: None,
            labels: Vec::new(),
            zoom: 1.,
        }
    }
}

/// The game card's id among the objects.
pub(crate) const CARD: u64 = u64::MAX;

impl Shapes {
    /// The objects it tells of, the boxes and the card, with their ids.
    pub(crate) fn objects(&self) -> impl Iterator<Item = (u64, Rect)> + '_ {
        self.boxes
            .iter()
            .copied()
            .chain(self.card.map(|at| (CARD, at)))
    }
}

/// A drawn quad this near a box's edges is the box.
const MATCH: f32 = 2.;

/// The pieces of `scene`, in logical pixels (`scale` device pixels each),
/// into `out` (cleared first), leaving out what lies in the game's words'
/// `areas`, and taking the flow diagram's boxes and faded labels from
/// `shapes`.
pub(crate) fn read(
    scene: &Scene,
    scale: f32,
    (areas, shapes): (&[Rect], &Shapes),
    out: &mut Vec<Prim>,
) {
    out.clear();
    let rect = |b: &Bounds<ScaledPixels>| {
        Rect::new(
            b.origin.x.0 / scale,
            b.origin.y.0 / scale,
            b.size.width.0 / scale,
            b.size.height.0 / scale,
        )
    };
    // GPUI paints by draw order, then by kind (quads first), then in
    // paint order: one key for "drawn over".
    let key = |order: u32, kind: u64, index: usize| {
        u64::from(order) << 32 | kind << 28 | u64::try_from(index).unwrap_or(0) & 0x0fff_ffff
    };
    let mine = |b: &Bounds<ScaledPixels>| {
        let at = rect(b);
        areas
            .iter()
            .chain(&shapes.card)
            .chain(&shapes.labels)
            .any(|a| a.contains(&at))
    };
    // Counted over the interface's quads only, so the game's words leave
    // the others' keys alone from frame to frame.
    let all = &scene.quads;
    // GPUI draws a box with a border and a fill as quads with the same
    // bounds next to each other (its fill sliced at its rounded corners,
    // its border apart): its fill alone is no row.
    let outlined = |j: usize| {
        let same = |k: &usize| all[*k].bounds == all[j].bounds;
        let before = (0..j).rev().take_while(same);
        let after = (j + 1..all.len()).take_while(same);
        before
            .chain(after)
            .any(|k| all[k].border_color.a > EDGE_SHOWS && has_border(&all[k]))
    };
    let quads = all.iter().enumerate().filter(|(_, q)| !mine(&q.bounds));
    let row = ROW * shapes.zoom;
    for (i, (j, q)) in quads.enumerate() {
        let alpha = q.background.as_solid().map(|c| c.a);
        let low = q.bounds.size.height.0 / scale <= row;
        let faint = if low { TINT_SHOWS } else { SHOWS };
        let shows = alpha.map_or(!q.background.is_transparent(), |a| a > faint);
        let edge = q.border_color.a > EDGE_SHOWS;
        let w = |e: ScaledPixels| if edge { e.0 / scale } else { 0. };
        let b = &q.border_widths;
        let at = rect(&q.bounds);
        let opaque = alpha.is_some_and(|a| a >= OPAQUE);
        let border = [w(b.top), w(b.right), w(b.bottom), w(b.left)];
        let kind = if shows && !opaque && low && border.iter().all(|w| *w <= 0.) && !outlined(j) {
            Kind::Tinted
        } else {
            Kind::Fill {
                shows,
                opaque,
                border,
            }
        };
        let prim = Prim {
            kind,
            at,
            clip: rect(&q.content_mask.bounds),
            order: key(q.order, 1, i),
        };
        // GPUI cuts a rounded quad into slices, each the whole quad
        // clipped to a part: one piece again, clipped to their union.
        match out.last_mut() {
            Some(last) if last.kind == prim.kind && last.at == prim.at => {
                last.clip = last.clip.union(&prim.clip);
                last.order = prim.order;
            }
            _ => out.push(prim),
        }
    }
    let mut push = |kind, at: &Bounds<ScaledPixels>, clip: &ContentMask<ScaledPixels>, order| {
        if !mine(at) {
            out.push(Prim {
                kind,
                at: rect(at),
                clip: rect(&clip.bounds),
                order,
            });
        }
    };
    for (i, s) in scene.underlines.iter().enumerate() {
        if s.color.a > SHOWS {
            push(Kind::Line, &s.bounds, &s.content_mask, key(s.order, 3, i));
        }
    }
    for (i, s) in scene.monochrome_sprites.iter().enumerate() {
        if s.color.a > SHOWS {
            push(Kind::Glyph, &s.bounds, &s.content_mask, key(s.order, 4, i));
        }
    }
    for (i, s) in scene.subpixel_sprites.iter().enumerate() {
        if s.color.a > SHOWS {
            push(Kind::Glyph, &s.bounds, &s.content_mask, key(s.order, 5, i));
        }
    }
    for (i, s) in scene.polychrome_sprites.iter().enumerate() {
        if s.opacity > SHOWS {
            push(Kind::Image, &s.bounds, &s.content_mask, key(s.order, 6, i));
        }
    }
    // The diagram's boxes, solid whole, as it laid them out, clipped to its
    // area, drawn when the frame drew them (so a menu or a drawer over them
    // hides them), else over everything.
    let area = shapes.area.unwrap_or_default();
    let near = |a: &Rect, b: &Rect| {
        (a.x - b.x).abs() <= MATCH
            && (a.y - b.y).abs() <= MATCH
            && (a.right() - b.right()).abs() <= MATCH
            && (a.bottom() - b.bottom()).abs() <= MATCH
    };
    let of_box = |p: &Prim, b: &Rect| matches!(p.kind, Kind::Fill { .. }) && near(&p.at, b);
    let drawn = |b: &Rect| {
        out.iter()
            .filter(|p| of_box(p, b))
            .map(|p| p.order)
            .max()
            .unwrap_or(u64::MAX)
    };
    let boxes: Vec<Prim> = shapes
        .boxes
        .iter()
        .map(|(_, at)| Prim {
            kind: Kind::Object,
            at: *at,
            clip: area,
            order: drawn(at),
        })
        .collect();
    // A box's own quads (its fill, its border) are snapped to device
    // pixels, a fraction past its layout: their border's thin floor would
    // hold the square in the air beside the box. The box stands for them.
    out.retain(|p| !boxes.iter().any(|b| of_box(p, &b.at)));
    out.extend(boxes);
    out.extend(shapes.card.map(|at| Prim {
        kind: Kind::Object,
        at,
        clip: at,
        order: u64::MAX,
    }));
}

/// Whether `q` has a border on any side.
fn has_border(q: &gpui::Quad) -> bool {
    let b = &q.border_widths;
    [b.top, b.right, b.bottom, b.left].iter().any(|w| w.0 > 0.)
}

#[cfg(test)]
mod tests {
    use gpui::Scene;

    use super::{Shapes, read};
    use crate::game::build::{Kind, Prim};
    use crate::game::rect::Rect;

    /// The diagram's boxes are solid from its own layout, whatever the
    /// frame drew there.
    #[test]
    fn the_flow_diagram_s_boxes_come_from_its_layout() {
        let shapes = Shapes {
            area: Some(Rect::new(300., 100., 800., 700.)),
            boxes: vec![
                (1, Rect::new(500., 400., 110., 36.)),
                (2, Rect::new(1050., 120., 110., 36.)),
            ],
            card: Some(Rect::new(900., 60., 230., 120.)),
            ..Shapes::default()
        };
        let mut out = Vec::new();
        read(&Scene::default(), 2., (&[], &shapes), &mut out);
        let boxes: Vec<_> = out.iter().filter(|p| p.kind == Kind::Object).collect();
        assert_eq!(boxes.len(), 3, "two boxes and the game's card");
        assert!(
            boxes[..2]
                .iter()
                .all(|p| p.clip == Rect::new(300., 100., 800., 700.))
        );
        assert_eq!(
            boxes[2].at,
            Rect::new(900., 60., 230., 120.),
            "the card whole"
        );
    }

    /// A box's own quads, drawn snapped to device pixels a fraction wider
    /// than its layout, are not read: the box stands for them, and their
    /// border's thin floor past its side would hold the square in the air.
    #[test]
    fn a_flow_box_s_own_quads_are_not_read() {
        use gpui::{Bounds, ContentMask, Corners, Edges, Quad, ScaledPixels, point, size};
        let laid = Rect::new(500., 400., 110.3, 36.);
        let shapes = Shapes {
            area: Some(Rect::new(0., 0., 1000., 800.)),
            boxes: vec![(1, laid)],
            ..Shapes::default()
        };
        let quad = |x: f32, w: f32| Quad {
            order: 1,
            border_style: gpui::BorderStyle::default(),
            bounds: Bounds::new(
                point(ScaledPixels(2. * x), ScaledPixels(800.)),
                size(ScaledPixels(2. * w), ScaledPixels(72.)),
            ),
            content_mask: ContentMask {
                bounds: Bounds::new(
                    point(ScaledPixels(0.), ScaledPixels(0.)),
                    size(ScaledPixels(2000.), ScaledPixels(1600.)),
                ),
            },
            background: gpui::transparent_black().into(),
            border_color: gpui::hsla(0.6, 0.1, 0.5, 1.),
            corner_radii: Corners::all(ScaledPixels(20.)),
            border_widths: Edges::all(ScaledPixels(2.)),
        };
        let mut scene = Scene::default();
        // The box's border, snapped; another card's, far from it.
        scene.insert_primitive(quad(500., 110.5));
        scene.insert_primitive(quad(700., 110.5));
        let mut out = Vec::new();
        read(&scene, 2., (&[], &shapes), &mut out);
        let at: Vec<(f32, bool)> = out
            .iter()
            .map(|p| (p.at.x, p.kind == Kind::Object))
            .collect();
        assert_eq!(at, vec![(700., false), (500., true)]);
    }

    /// A large fill painted under half opaque is not ground, a tinted row,
    /// pill or chip is (a selected row, a "To review" tag).
    #[test]
    fn what_is_painted_faint_is_not_ground() {
        use gpui::{Bounds, ContentMask, Corners, Edges, Quad, ScaledPixels, point, size};
        let tall = |x: f32, alpha: f32, h: f32| Quad {
            order: 1,
            border_style: gpui::BorderStyle::default(),
            bounds: Bounds::new(
                point(ScaledPixels(x), ScaledPixels(100.)),
                size(ScaledPixels(40.), ScaledPixels(h)),
            ),
            content_mask: ContentMask {
                bounds: Bounds::new(
                    point(ScaledPixels(0.), ScaledPixels(0.)),
                    size(ScaledPixels(2000.), ScaledPixels(2000.)),
                ),
            },
            background: gpui::hsla(0.6, 0.5, 0.5, alpha).into(),
            border_color: gpui::transparent_black(),
            corner_radii: Corners::all(ScaledPixels(3.)),
            border_widths: Edges::default(),
        };
        let quad = |x: f32, alpha: f32| tall(x, alpha, 20.);
        let mut scene = Scene::default();
        for (x, alpha) in [(10., 1.), (100., 0.15), (200., 0.05), (300., 0.6)] {
            scene.insert_primitive(quad(x, alpha));
        }
        // A wash over a pane: large and faint.
        scene.insert_primitive(tall(400., 0.3, 300.));
        let mut out = Vec::new();
        read(&scene, 1., (&[], &Shapes::default()), &mut out);
        let shown = |out: &[Prim], kind: fn(&Kind) -> bool| -> Vec<f32> {
            out.iter()
                .filter(|p| kind(&p.kind))
                .map(|p| p.at.x)
                .collect()
        };
        let fill = |k: &Kind| matches!(k, Kind::Fill { shows: true, .. });
        let object = |k: &Kind| *k == Kind::Tinted;
        assert_eq!(shown(&out, fill), vec![10.]);
        // The tinted ones are rows: solid whole when they hold text.
        assert_eq!(shown(&out, object), vec![100., 300.]);
        // A selected row of two lines, 66 high at 125 % zoom: a row too;
        // as high at 100 %, a fill too faint to be ground.
        let mut scene = Scene::default();
        scene.insert_primitive(tall(10., 0.15, 66.));
        let zoomed = Shapes {
            zoom: 1.25,
            ..Shapes::default()
        };
        read(&scene, 1., (&[], &zoomed), &mut out);
        assert_eq!(shown(&out, object), vec![10.]);
        read(&scene, 1., (&[], &Shapes::default()), &mut out);
        assert!(shown(&out, object).is_empty() && shown(&out, fill).is_empty());
        // The user's message, outlined: GPUI draws its border and its fill
        // as two quads. Its fill is no row: only its edges are ground.
        let mut outline = tall(10., 0., 60.);
        outline.border_color = gpui::hsla(0.6, 0.9, 0.6, 0.5);
        outline.border_widths = Edges::all(ScaledPixels(1.));
        let mut scene = Scene::default();
        scene.insert_primitive(outline);
        scene.insert_primitive(tall(10., 0.15, 60.));
        read(&scene, 1., (&[], &Shapes::default()), &mut out);
        assert!(shown(&out, object).is_empty(), "not solid whole");
        // Its fill alone, as high: a row, solid whole.
        let mut scene = Scene::default();
        scene.insert_primitive(tall(10., 0.15, 60.));
        read(&scene, 1., (&[], &Shapes::default()), &mut out);
        assert_eq!(shown(&out, object), vec![10.]);
        // A see-through fill with a half-strong border (the user's own
        // message): its border is read (its fill, a bordered card's, is
        // scenery to `build`).
        let mut bubble = tall(500., 0.15, 60.);
        bubble.border_color = gpui::hsla(0.6, 0.9, 0.6, 0.5);
        bubble.border_widths = Edges::all(ScaledPixels(1.));
        let mut faded = quad(600., 0.05);
        faded.border_color = gpui::hsla(0.6, 0.1, 0.3, 0.22);
        faded.border_widths = Edges::all(ScaledPixels(1.));
        let mut scene = Scene::default();
        scene.insert_primitive(bubble);
        scene.insert_primitive(faded);
        read(&scene, 1., (&[], &Shapes::default()), &mut out);
        let kinds: Vec<_> = out.iter().map(|p| (p.at.x, p.kind)).collect();
        assert!(
            matches!(kinds[0], (x, Kind::Fill { border, .. }) if (x - 500.).abs() < 0.5 && border[0] > 0.),
            "{kinds:?}"
        );
        assert!(
            matches!(kinds[1], (_, Kind::Fill { shows: false, border, .. }) if border.iter().all(|w| *w == 0.)),
            "a faded label's border is not read: {kinds:?}"
        );
        // An arrow's label, wherever its pill: nothing of it read.
        let shapes = Shapes {
            labels: vec![Rect::new(290., 90., 60., 40.)],
            ..Shapes::default()
        };
        read(&scene, 1., (&[], &shapes), &mut out);
        assert!(out.iter().all(|p| (p.at.x - 300.).abs() > 0.5), "{out:?}");
    }
}
