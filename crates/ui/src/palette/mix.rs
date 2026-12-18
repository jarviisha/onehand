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

    /// The pairs the frozen table mixes: two hues, a hue and nothing, a
    /// thinned ink over a page, a colour with itself, black and white, and
    /// two thinned hues.
    fn pairs() -> [(Hsla, Hsla); 6] {
        let rgba = |r: f32, g: f32, b: f32, a: f32| Hsla::from(Rgba { r, g, b, a });
        let red = rgba(0.86, 0.2, 0.18, 1.);
        let blue = rgba(0.16, 0.45, 0.92, 1.);
        let green = rgba(0.13, 0.62, 0.33, 1.);
        [
            (red, blue),
            (blue, rgba(0., 0., 0., 0.)),
            (rgba(0.23, 0.23, 0.23, 0.16), rgba(1., 1., 1., 1.)),
            (green, green),
            (rgba(0., 0., 0., 1.), rgba(1., 1., 1., 1.)),
            (rgba(0.9, 0.7, 0.1, 0.5), rgba(0.6, 0.2, 0.8, 0.3)),
        ]
    }

    /// The factors the table mixes at, 1.5 holding the clamp.
    const FACTORS: [f32; 4] = [0., 0.3, 0.5, 1.5];

    /// A mix lands where the table says, each channel within 1e-4. The
    /// table was the library's own mix, taken while ours agreed with it.
    #[test]
    fn a_mix_lands_where_the_table_says() {
        let mut frozen = MIXED.iter();
        for (one, two) in pairs() {
            for factor in FACTORS {
                let ours = Rgba::from(Mix::mix_oklab(one, two, factor));
                let want = frozen.next().expect("a row per mix");
                for (ours, want) in [ours.r, ours.g, ours.b, ours.a].into_iter().zip(*want) {
                    assert!(
                        (ours - want).abs() < 1e-4,
                        "{one:?} with {two:?} at {factor}: {ours} against {want}"
                    );
                }
            }
        }
        assert!(frozen.next().is_none());
    }

    /// Each mix's red, green, blue and alpha, pair by pair, factor by factor.
    const MIXED: [[f32; 4]; 24] = [
        [0.15999979, 0.45000005, 0.92, 1.0],
        [0.46046194, 0.4373905, 0.72408164, 1.0],
        [0.5904027, 0.40768462, 0.5907758, 1.0],
        [0.8599998, 0.20000078, 0.17999995, 1.0],
        [0.0, 0.0, 0.0, 0.0],
        [0.15999979, 0.45000005, 0.92, 0.3],
        [0.15999979, 0.45000005, 0.92, 0.5],
        [0.15999979, 0.45000005, 0.92, 1.0],
        [0.99999994, 0.99999994, 0.9999997, 1.0],
        [0.94536453, 0.94536465, 0.94536453, 0.74799997],
        [0.8832961, 0.8832962, 0.88329595, 0.58],
        [0.22999999, 0.22999999, 0.23000002, 0.16],
        [0.12999928, 0.62, 0.32999983, 1.0],
        [0.12999928, 0.62, 0.32999983, 1.0],
        [0.12999928, 0.62, 0.32999983, 1.0],
        [0.12999928, 0.62, 0.32999983, 1.0],
        [0.99999994, 0.99999994, 0.9999997, 1.0],
        [0.6204993, 0.62049943, 0.6204992, 1.0],
        [0.3885728, 0.38857284, 0.38857275, 1.0],
        [0.0, 0.0, 0.0, 1.0],
        [0.6, 0.19999993, 0.79999983, 0.3],
        [0.71001476, 0.4630707, 0.6298437, 0.36],
        [0.77397704, 0.55449003, 0.51863265, 0.4],
        [0.9000001, 0.7, 0.09999859, 0.5],
    ];

    /// A whole factor gives the first colour, none the second, and two
    /// colours of nothing mix to nothing.
    #[test]
    fn the_ends_of_a_mix_are_its_colours() {
        let near = |a: Rgba, b: Rgba| {
            [a.r - b.r, a.g - b.g, a.b - b.b, a.a - b.a]
                .iter()
                .all(|d| d.abs() < 1e-4)
        };
        for (one, two) in pairs() {
            assert!(
                near(Mix::mix_oklab(one, two, 1.).into(), one.into()),
                "{one:?}"
            );
            assert!(
                near(Mix::mix_oklab(one, two, 0.).into(), two.into()),
                "{two:?}"
            );
        }
        let nothing = Hsla::from(Rgba {
            r: 0.,
            g: 0.,
            b: 0.,
            a: 0.,
        });
        assert_eq!(Rgba::from(Mix::mix_oklab(nothing, nothing, 0.5)).a, 0.);
    }
}
