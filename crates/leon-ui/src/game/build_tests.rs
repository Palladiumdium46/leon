//! What of a frame is ground (GAME-1), from synthetic frames.

use super::build::{Builder, Kind, Prim};
use super::rect::Rect;

const WINDOW: Rect = Rect::new(0., 0., 1000., 800.);

fn glyph(x: f32, y: f32, w: f32, h: f32, order: u64) -> Prim {
    Prim {
        kind: Kind::Glyph,
        at: Rect::new(x, y, w, h),
        clip: WINDOW,
        order,
    }
}

fn fill(at: Rect, opaque: bool, border: [f32; 4], order: u64) -> Prim {
    Prim {
        kind: Kind::Fill {
            shows: true,
            opaque,
            border,
        },
        at,
        clip: WINDOW,
        order,
    }
}

fn build(prims: &[Prim]) -> Vec<Rect> {
    let mut out = Vec::new();
    Builder::default().build(prims, WINDOW.w, WINDOW.h, &mut out);
    out.sort_by(|a, b| {
        (a.y, a.x)
            .partial_cmp(&(b.y, b.x))
            .unwrap_or(std::cmp::Ordering::Equal)
    });
    out
}

/// A word's letters: `count` glyphs 7 wide, 1 apart, some taller.
fn word(x: f32, y: f32, count: u8, order: u64) -> Vec<Prim> {
    (0..count)
        .map(|i| {
            let tall = i % 3 == 0;
            let top = if tall { y - 3. } else { y };
            let h = if tall { 13. } else { 10. };
            glyph(x + f32::from(i) * 8., top, 7., h, order)
        })
        .collect()
}

#[test]
fn the_glyphs_of_a_line_make_one_box() {
    // Two words a space apart, then a far word on the same line, then a
    // line below.
    let mut prims = word(10., 100., 5, 2);
    prims.extend(word(54., 100., 4, 2));
    prims.extend(word(400., 101., 3, 2));
    prims.extend(word(10., 120., 6, 2));
    let solids = build(&prims);
    assert_eq!(
        solids,
        vec![
            Rect::new(10., 97., 75., 13.),
            Rect::new(400., 98., 23., 13.),
            Rect::new(10., 117., 47., 13.),
        ]
    );
}

#[test]
fn small_boxes_are_solid_large_fills_only_by_their_drawn_edges() {
    let cases = [
        // A button: solid whole.
        (
            fill(Rect::new(10., 10., 80., 24.), true, [0.; 4], 2),
            vec![Rect::new(10., 10., 80., 24.)],
        ),
        // A pane: scenery.
        (
            fill(Rect::new(0., 0., 300., 800.), true, [0.; 4], 1),
            vec![],
        ),
        // A card with a border: its top and bottom only.
        (
            fill(Rect::new(100., 100., 400., 60.), false, [1.; 4], 2),
            vec![
                Rect::new(100., 100., 400., 1.),
                Rect::new(100., 159., 400., 1.),
            ],
        ),
        // A pane's divider: a thin line taller than a wall may be.
        (
            fill(Rect::new(300., 0., 1., 800.), true, [0.; 4], 2),
            vec![],
        ),
        // A short upright line: a wall.
        (
            fill(Rect::new(300., 0., 1., 30.), true, [0.; 4], 2),
            vec![Rect::new(300., 0., 1., 30.)],
        ),
        // A hairline under a header: a floor.
        (
            fill(Rect::new(0., 48., 1000., 1.), true, [0.; 4], 2),
            vec![Rect::new(0., 48., 1000., 1.)],
        ),
    ];
    for (prim, expected) in cases {
        assert_eq!(build(&[prim]), expected, "{prim:?}");
    }
    // Nothing drawn: nothing solid.
    let empty = Prim {
        kind: Kind::Fill {
            shows: false,
            opaque: false,
            border: [0.; 4],
        },
        ..fill(Rect::new(10., 10., 20., 20.), false, [0.; 4], 2)
    };
    assert_eq!(build(&[empty]), vec![]);
}

#[test]
fn what_is_clipped_or_covered_is_not_ground() {
    let line = |order| word(10., 300., 4, order);
    // Scrolled half out of its list: only what shows.
    let mut clipped = line(2);
    for p in &mut clipped {
        p.clip = Rect::new(0., 302., 1000., 500.);
    }
    assert_eq!(build(&clipped), vec![Rect::new(10., 302., 31., 8.)]);
    // A drawer drawn over it: gone; drawn under it: still there.
    let drawer = fill(Rect::new(0., 200., 500., 400.), true, [0.; 4], 10);
    let mut over = line(2);
    over.push(drawer);
    assert_eq!(build(&over), vec![]);
    let mut under = line(20);
    under.push(drawer);
    assert_eq!(build(&under), vec![Rect::new(10., 297., 31., 13.)]);
    // A menu over half of it: the half that shows only.
    let mut half = line(2);
    half.push(fill(Rect::new(25., 250., 300., 200.), true, [0.; 4], 10));
    assert_eq!(build(&half), vec![Rect::new(10., 297., 15., 13.)]);
    // A small see-through tint hides nothing.
    let mut tinted = line(2);
    tinted.push(fill(Rect::new(0., 260., 400., 100.), false, [0.; 4], 10));
    assert_eq!(build(&tinted), vec![Rect::new(10., 297., 31., 13.)]);
}

#[test]
fn nothing_under_a_scrim_is_ground_and_things_go_in_its_panel() {
    // A line, then a scrim over the window, then a drawer's panel with a
    // line of its own in it.
    let panel = Rect::new(200., 100., 600., 600.);
    let mut prims = word(10., 300., 4, 2);
    prims.push(fill(WINDOW, false, [0.; 4], 10));
    prims.push(fill(panel, true, [0.; 4], 20));
    prims.extend(word(300., 400., 4, 30));
    // A flow box drawn before the scrim: hidden too.
    prims.push(Prim {
        kind: Kind::Object,
        at: Rect::new(20., 500., 110., 36.),
        clip: WINDOW,
        order: 3,
    });
    let mut builder = Builder::default();
    let mut out = Vec::new();
    builder.build(&prims, WINDOW.w, WINDOW.h, &mut out);
    assert_eq!(
        out,
        vec![Rect::new(300., 397., 31., 13.)],
        "only the panel's line"
    );
    assert_eq!(builder.open, vec![panel], "things go in the panel");
    // No scrim: anywhere.
    builder.build(&word(10., 300., 4, 2), WINDOW.w, WINDOW.h, &mut out);
    assert_eq!(builder.open, Vec::<Rect>::new());
}

#[test]
fn an_opaque_bar_and_a_wash_are_scenery() {
    let tint = |at: Rect, opaque: bool| Prim {
        kind: Kind::Fill {
            shows: true,
            opaque,
            border: [0.; 4],
        },
        at,
        clip: WINDOW,
        order: 1,
    };
    // A header bar, opaque: scenery (a tinted row is an object: `scene`).
    assert_eq!(build(&[tint(Rect::new(0., 0., 600., 48.), true)]), vec![]);
    // A see-through wash over a pane: scenery.
    assert_eq!(
        build(&[tint(Rect::new(0., 200., 600., 400.), false)]),
        vec![]
    );
}

/// A table's column line is a box drawn by its right border alone, with no
/// fill (gpui-base 0.12's markdown tables, read 2026-12-07): no wall, so
/// the square runs from column to column; a box drawn whole is still
/// ground.
#[test]
fn a_table_s_column_line_is_no_wall() {
    let line = |border: [f32; 4]| Prim {
        kind: Kind::Fill {
            shows: false,
            opaque: false,
            border,
        },
        at: Rect::new(300., 100., 24., 40.),
        clip: WINDOW,
        order: 1,
    };
    assert_eq!(build(&[line([0., 1., 0., 0.])]), vec![], "a column line");
    assert_eq!(build(&[line([0., 1., 0., 1.])]), vec![], "both sides");
    let outlined = line([1., 1., 1., 1.]);
    assert_eq!(build(&[outlined]), vec![outlined.at], "an outlined button");
}

/// A tinted row is solid whole when it holds text (a selected row, a tag);
/// an empty one (the filled spacer between a table's columns) is no wall.
#[test]
fn an_empty_tinted_box_is_no_wall() {
    let row = Rect::new(300., 100., 90., 30.);
    let tinted = Prim {
        kind: Kind::Tinted,
        at: row,
        clip: WINDOW,
        order: 1,
    };
    assert_eq!(build(&[tinted]), vec![], "an empty spacer");
    let mut with_text = word(310., 110., 3, 2);
    with_text.push(tinted);
    assert!(build(&with_text).contains(&row), "a row with its text");
}
