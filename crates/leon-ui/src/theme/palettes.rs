//! Each theme's colours for the tokens of [`super`] (SETTINGS-7), as
//! `0xRRGGBBAA` (design.md, Colour). Values from each theme's own palette,
//! read on 2026-12-26: Primer dark (GitHub theme v1.4.3), Catppuccin Mocha
//! (catppuccin.com/palette) and Nord (nordtheme.com/docs/colors-and-palettes).

use leon_domain::Theme;

/// One theme's colour for each token.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Palette {
    pub window: u32,
    pub panel: u32,
    pub surface: u32,
    pub surface_2: u32,
    pub overlay: u32,
    pub border: u32,
    pub border_strong: u32,
    pub fg: u32,
    pub fg_muted: u32,
    pub fg_faint: u32,
    pub accent: u32,
    pub accent_soft: u32,
    pub on_accent: u32,
    pub warn: u32,
    pub err: u32,
    pub ok: u32,
    pub merged: u32,
    pub add_bg: u32,
    pub add_gutter: u32,
    pub del_bg: u32,
    pub del_gutter: u32,
    pub scrim: u32,
}

/// `theme`'s colours.
pub(crate) fn of(theme: Theme) -> &'static Palette {
    match theme {
        Theme::Default => &DEFAULT,
        Theme::Pastel => &PASTEL,
        Theme::Nord => &NORD,
    }
}

/// GitHub's Primer dark, as GitHub Copilot's app uses it.
const DEFAULT: Palette = Palette {
    window: 0x0d11_17ff,
    panel: 0x151b_23ff,
    surface: 0x2128_30ff,
    surface_2: 0x262c_36ff,
    overlay: 0x0104_09ff,
    border: 0x3d44_4d99,
    border_strong: 0x3d44_4dff,
    fg: 0xf0f6_fcff,
    fg_muted: 0x9198_a1ff,
    fg_faint: 0x656c_76ff,
    accent: 0x4493_f8ff,
    accent_soft: 0x388b_fd26,
    on_accent: 0x0d11_17ff,
    warn: 0xd299_22ff,
    err: 0xf851_49ff,
    // GitHub's success green (3fb950), a shade calmer.
    ok: 0x42a3_53ff,
    merged: 0xab7d_f8ff,
    // Diff lines a clear green and red, stronger than GitHub's.
    add_bg: 0x2ea0_4333,
    add_gutter: 0x3fb9_5059,
    del_bg: 0xf851_492e,
    del_gutter: 0xf851_4959,
    scrim: 0x0104_0999,
};

/// Catppuccin Mocha: base, mantle and crust; text, subtext0, overlay0;
/// blue, yellow, red, green, mauve.
const PASTEL: Palette = Palette {
    window: 0x1e1e_2eff,
    panel: 0x1818_25ff,
    surface: 0x3132_44ff,
    surface_2: 0x4547_5aff,
    overlay: 0x1111_1bff,
    border: 0x585b_7099,
    border_strong: 0x585b_70ff,
    fg: 0xcdd6_f4ff,
    fg_muted: 0xa6ad_c8ff,
    fg_faint: 0x6c70_86ff,
    accent: 0x89b4_faff,
    accent_soft: 0x89b4_fa26,
    on_accent: 0x1111_1bff,
    warn: 0xf9e2_afff,
    err: 0xf38b_a8ff,
    ok: 0xa6e3_a1ff,
    merged: 0xcba6_f7ff,
    add_bg: 0xa6e3_a133,
    add_gutter: 0xa6e3_a159,
    del_bg: 0xf38b_a82e,
    del_gutter: 0xf38b_a859,
    scrim: 0x1111_1b99,
};

/// Nord: Polar Night for surfaces (nord1 for panels and popups, as Nord
/// says), Snow Storm for text (nord4 at 70 % and 45 % for the quieter
/// ones: Nord has no grey in between), nord8 the primary accent, Aurora
/// for states.
const NORD: Palette = Palette {
    window: 0x2e34_40ff,
    panel: 0x3b42_52ff,
    surface: 0x434c_5eff,
    surface_2: 0x4c56_6aff,
    overlay: 0x3b42_52ff,
    border: 0x4c56_6a99,
    border_strong: 0x4c56_6aff,
    fg: 0xecef_f4ff,
    fg_muted: 0xd8de_e9b3,
    fg_faint: 0xd8de_e973,
    accent: 0x88c0_d0ff,
    accent_soft: 0x88c0_d026,
    on_accent: 0x2e34_40ff,
    warn: 0xebcb_8bff,
    err: 0xbf61_6aff,
    ok: 0xa3be_8cff,
    merged: 0xb48e_adff,
    add_bg: 0xa3be_8c33,
    add_gutter: 0xa3be_8c59,
    del_bg: 0xbf61_6a2e,
    del_gutter: 0xbf61_6a59,
    // Nord's darkest, stronger: it is the window's colour.
    scrim: 0x2e34_40cc,
};

#[cfg(test)]
mod tests {
    use leon_domain::Theme;

    use super::of;

    /// `colour` (`0xRRGGBBAA`) laid over the opaque `under`, as 0–255 channels.
    fn over(colour: u32, under: u32) -> [f64; 3] {
        let alpha = f64::from(colour & 0xff) / 255.;
        [24, 16, 8].map(|shift| {
            let top = f64::from((colour >> shift) & 0xff);
            let bottom = f64::from((under >> shift) & 0xff);
            top * alpha + bottom * (1. - alpha)
        })
    }

    /// WCAG's contrast ratio of two colours.
    fn contrast(a: [f64; 3], b: [f64; 3]) -> f64 {
        let luminance = |c: [f64; 3]| {
            let [r, g, b] = c.map(|v| {
                let v = v / 255.;
                if v <= 0.039_28 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            });
            0.2126 * r + 0.7152 * g + 0.0722 * b
        };
        let (la, lb) = (luminance(a), luminance(b));
        (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
    }

    #[test]
    fn every_theme_keeps_text_readable_on_the_window_and_the_panes() {
        for theme in Theme::ALL {
            let p = of(theme);
            for (place, ground) in [("window", p.window), ("panel", p.panel)] {
                let ground_rgb = over(ground, 0);
                for (text, colour, least) in [
                    ("fg", p.fg, 7.),
                    ("fg_muted", p.fg_muted, 4.5),
                    ("fg_faint", p.fg_faint, 2.5),
                ] {
                    let ratio = contrast(over(colour, ground), ground_rgb);
                    assert!(
                        ratio >= least,
                        "{theme:?}: {text} on {place} is {ratio:.1}, under {least}"
                    );
                }
            }
        }
    }

    #[test]
    fn every_theme_gives_each_state_its_own_colour() {
        for theme in Theme::ALL {
            let p = of(theme);
            let states = [
                ("accent", p.accent),
                ("warn", p.warn),
                ("err", p.err),
                ("ok", p.ok),
                ("merged", p.merged),
            ];
            for (i, (a, ca)) in states.iter().enumerate() {
                for (b, cb) in states.iter().skip(i + 1) {
                    assert_ne!(ca, cb, "{theme:?}: {a} and {b}");
                }
            }
        }
    }
}
