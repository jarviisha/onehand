//! Mixing two colours as the eye sees them: in Oklab, alpha premultiplied,
//! as CSS `color-mix(in oklab, ...)` does. The matrices are Björn Ottosson's,
//! from Oklab's definition.

use gpui::{Hsla, Rgba};

/// A colour mixed with another.
pub(crate) trait Mix {
    /// `self` at `factor` (clamped to 0..=1) and `other` at the rest.
    fn mix_oklab(self, other: Hsla, factor: f32) -> Hsla;

    /// `self` at `factor` and `other` at the rest, channel by channel in
    /// sRGB, alpha straight.
    fn mix_srgb(self, other: Hsla, factor: f32) -> Hsla;
}

impl Mix for Hsla {
    fn mix_oklab(self, other: Hsla, factor: f32) -> Hsla {
        let factor = factor.clamp(0., 1.);
        let rest = 1. - factor;
        let alpha = self.a * factor + other.a * rest;
        if alpha == 0. {
            return Hsla::transparent_black();
        }
        let (one, two) = (oklab(self.into()), oklab(other.into()));
        let mixed = |i: usize| (one[i] * self.a * factor + two[i] * other.a * rest) / alpha;
        let [r, g, b] = srgb([mixed(0), mixed(1), mixed(2)]);
        Rgba { r, g, b, a: alpha }.into()
    }

    fn mix_srgb(self, other: Hsla, factor: f32) -> Hsla {
        let (one, two) = (self.to_rgb(), other.to_rgb());
        let mix = |a: f32, b: f32| a * factor + b * (1. - factor);
        Rgba {
            r: mix(one.r, two.r),
            g: mix(one.g, two.g),
            b: mix(one.b, two.b),
            a: mix(one.a, two.a),
        }
        .into()
    }
}

/// An sRGB channel made linear.
fn linear(c: f32) -> f32 {
    match c <= 0.04045 {
        true => c / 12.92,
        false => ((c + 0.055) / 1.055).powf(2.4),
    }
}

/// A linear channel back in sRGB, held in range.
fn gamma(c: f32) -> f32 {
    let c = match c <= 0.003_130_8 {
        true => 12.92 * c,
        false => 1.055 * c.powf(1. / 2.4) - 0.055,
    };
    c.clamp(0., 1.)
}

/// An sRGB colour's Oklab coordinates, L, a and b.
fn oklab(c: Rgba) -> [f32; 3] {
    let (r, g, b) = (linear(c.r), linear(c.g), linear(c.b));
    let l = (0.412_221_47 * r + 0.536_332_55 * g + 0.051_445_99 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    [
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    ]
}

/// Oklab coordinates back in sRGB, each channel held in range.
fn srgb([l, a, b]: [f32; 3]) -> [f32; 3] {
    let cube = |x: f32| x * x * x;
    let l_ = cube(l + 0.396_337_78 * a + 0.215_803_76 * b);
    let m_ = cube(l - 0.105_561_346 * a - 0.063_854_17 * b);
    let s_ = cube(l - 0.089_484_18 * a - 1.291_485_5 * b);
    [
        gamma(4.076_741_7 * l_ - 3.307_711_6 * m_ + 0.230_969_94 * s_),
        gamma(-1.268_438 * l_ + 2.609_757_4 * m_ - 0.341_319_38 * s_),
        gamma(-0.004_196_086_3 * l_ - 0.703_418_6 * m_ + 1.707_614_7 * s_),
    ]
}

#[cfg(test)]
mod tests {
    use super::Mix;
    use gpui::{Hsla, Rgba};

    /// While the library still draws parts, a mix lands where the library's
    /// own lands, over the palette's slots in both modes and over thinned
    /// colours, at every factor the app uses and the ends.
    #[test]
    fn a_mix_lands_where_the_library_one_does() {
        let mut colours: Vec<Hsla> = Vec::new();
        for dark in [false, true] {
            let p = super::super::setup::own_for_test(dark);
            colours.extend([
                p.background,
                p.foreground,
                p.muted,
                p.muted_foreground,
                p.input,
                p.transparent,
                p.accent,
                p.red,
                p.green,
                p.blue,
                p.yellow,
                p.magenta,
                p.cyan,
                p.foreground.alpha(0.16),
            ]);
        }
        for one in &colours {
            for two in &colours {
                for factor in [0., 0.08, 0.15, 0.3, 0.5, 0.7, 0.8, 1., 1.5] {
                    let ours = Rgba::from(Mix::mix_oklab(*one, *two, factor));
                    let theirs = Rgba::from(gpui_component::Colorize::mix_oklab(one, *two, factor));
                    for (ours, theirs) in [
                        (ours.r, theirs.r),
                        (ours.g, theirs.g),
                        (ours.b, theirs.b),
                        (ours.a, theirs.a),
                    ] {
                        assert!(
                            (ours - theirs).abs() < 1e-4,
                            "{one:?} with {two:?} at {factor}: {ours} against {theirs}"
                        );
                    }
                }
            }
        }
    }
}
