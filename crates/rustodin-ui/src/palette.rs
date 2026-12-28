//! Tonal palettes in the way of Material 3: one accent gives every color.
//!
//! A tone is the lightness L* of CIE, from 0 to 100. Two colors whose tones are
//! 50 apart always have a contrast of at least 4.5, whatever the accent is.

use std::sync::OnceLock;

use eframe::egui::Color32;
use rustodin_storage::Accent;

/// The roles of Material 3 that the window uses.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct Scheme {
    pub(crate) dark: bool,
    pub(crate) primary: Color32,
    pub(crate) on_primary: Color32,
    pub(crate) primary_container: Color32,
    pub(crate) on_primary_container: Color32,
    pub(crate) secondary_container: Color32,
    pub(crate) on_secondary_container: Color32,
    pub(crate) tertiary_container: Color32,
    pub(crate) on_tertiary_container: Color32,
    pub(crate) surface: Color32,
    pub(crate) container_lowest: Color32,
    pub(crate) container_low: Color32,
    pub(crate) container: Color32,
    pub(crate) container_high: Color32,
    pub(crate) container_highest: Color32,
    pub(crate) on_surface: Color32,
    pub(crate) on_surface_variant: Color32,
    pub(crate) outline: Color32,
    pub(crate) outline_variant: Color32,
}

impl Scheme {
    /// Behind everything.
    pub(crate) const fn page(&self) -> Color32 {
        if self.dark {
            self.surface
        } else {
            self.container
        }
    }

    /// A group of things that belong together.
    pub(crate) const fn card(&self) -> Color32 {
        if self.dark {
            self.container
        } else {
            self.container_lowest
        }
    }

    /// A dialog or a menu.
    pub(crate) const fn dialog(&self) -> Color32 {
        if self.dark {
            self.container_high
        } else {
            self.container_low
        }
    }

    /// Where something is typed or dropped.
    pub(crate) const fn field(&self) -> Color32 {
        self.container_highest
    }
}

/// The meaning of a color, never the color itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tone {
    /// Connected. It has the color of the accent.
    Blue,
    /// Finished with success.
    Green,
    /// Warning.
    Amber,
    /// Error or incompatibility.
    Red,
    /// Disconnected, unknown or inactive.
    Grey,
    /// Reading or checking.
    Violet,
}

impl Tone {
    #[cfg(test)]
    pub(crate) const ALL: [Self; 6] = [
        Self::Blue,
        Self::Green,
        Self::Amber,
        Self::Red,
        Self::Grey,
        Self::Violet,
    ];

    /// Hue and chroma, for the meanings that are the same with every accent.
    const fn hue(self) -> Option<(f64, f64)> {
        match self {
            Self::Blue | Self::Grey => None,
            Self::Green => Some((148.0, 0.13)),
            Self::Amber => Some((78.0, 0.13)),
            Self::Red => Some((25.0, 0.16)),
            Self::Violet => Some((300.0, 0.12)),
        }
    }

    /// Background of a chip or of a notice.
    pub(crate) fn fill(self, scheme: &Scheme) -> Color32 {
        match self.hue() {
            Some((hue, chroma)) => tonal(hue, chroma, if scheme.dark { 30.0 } else { 90.0 }),
            None if self == Self::Blue => scheme.primary_container,
            None => scheme.container_highest,
        }
    }

    /// Text and icons in this tone, readable on surfaces and on [`Tone::fill`].
    pub(crate) fn ink(self, scheme: &Scheme) -> Color32 {
        match self.hue() {
            Some((hue, chroma)) => tonal(hue, chroma, if scheme.dark { 88.0 } else { 30.0 }),
            None if self == Self::Blue => scheme.on_primary_container,
            None => scheme.on_surface_variant,
        }
    }

    /// A strong background, for the one button that matters, and what goes on it.
    pub(crate) fn solid(self, scheme: &Scheme) -> (Color32, Color32) {
        match self.hue() {
            Some((hue, chroma)) => {
                let (back, front) = if scheme.dark {
                    (80.0, 20.0)
                } else {
                    (40.0, 100.0)
                };
                (tonal(hue, chroma, back), tonal(hue, chroma, front))
            }
            None => (scheme.primary, scheme.on_primary),
        }
    }
}

/// The colors for one accent. They are calculated once.
pub(crate) fn scheme(accent: Accent, dark: bool) -> &'static Scheme {
    static CELLS: [OnceLock<Scheme>; Accent::ALL.len() * 2] =
        [const { OnceLock::new() }; Accent::ALL.len() * 2];
    let index = Accent::ALL.iter().position(|a| *a == accent).unwrap_or(0);
    CELLS[index * 2 + usize::from(dark)].get_or_init(|| build(accent, dark))
}

/// The color of the accent itself, for choosing one.
pub(crate) fn swatch(accent: Accent) -> Color32 {
    let (hue, chroma) = seed(accent);
    tonal(hue, chroma, 55.0)
}

/// Hue in degrees and chroma, in OKLCH.
const fn seed(accent: Accent) -> (f64, f64) {
    match accent {
        Accent::Blue => (258.0, 0.15),
        Accent::Violet => (293.0, 0.16),
        Accent::Pink => (352.0, 0.15),
        Accent::Orange => (48.0, 0.13),
        Accent::Green => (145.0, 0.12),
        Accent::Teal => (195.0, 0.10),
    }
}

fn build(accent: Accent, dark: bool) -> Scheme {
    let (hue, chroma) = seed(accent);
    let pick = |light: f64, night: f64| if dark { night } else { light };
    let primary = |light, night| tonal(hue, chroma, pick(light, night));
    let secondary = |light, night| tonal(hue, chroma * 0.42, pick(light, night));
    let tertiary = |light, night| tonal(hue + 55.0, chroma * 0.75, pick(light, night));
    let neutral = |light, night| tonal(hue, 0.011, pick(light, night));
    let variant = |light, night| tonal(hue, 0.022, pick(light, night));
    Scheme {
        dark,
        primary: primary(40.0, 80.0),
        on_primary: primary(100.0, 20.0),
        primary_container: primary(90.0, 30.0),
        on_primary_container: primary(28.0, 90.0),
        secondary_container: secondary(90.0, 30.0),
        on_secondary_container: secondary(28.0, 90.0),
        tertiary_container: tertiary(90.0, 30.0),
        on_tertiary_container: tertiary(28.0, 90.0),
        surface: neutral(98.0, 6.0),
        container_lowest: neutral(100.0, 4.0),
        container_low: neutral(96.0, 10.0),
        container: neutral(94.0, 12.0),
        container_high: neutral(92.0, 17.0),
        container_highest: neutral(89.0, 22.0),
        on_surface: neutral(10.0, 91.0),
        on_surface_variant: variant(30.0, 80.0),
        outline: variant(50.0, 60.0),
        outline_variant: variant(80.0, 30.0),
    }
}

/// The color with this hue and tone, with as much of the chroma as fits.
fn tonal(hue: f64, chroma: f64, tone: f64) -> Color32 {
    // Relative luminance of L*.
    let target = if tone > 8.0 {
        ((tone + 16.0) / 116.0).powi(3)
    } else {
        tone / 903.3
    };
    // The search below only comes close to the two ends.
    if tone >= 100.0 {
        return Color32::WHITE;
    }
    if tone <= 0.0 {
        return Color32::BLACK;
    }
    let mut chroma = chroma;
    loop {
        let (mut low, mut high) = (0.0, 1.0);
        for _ in 0..22 {
            let middle = (low + high) / 2.0;
            if luminance(linear(middle, chroma, hue)) < target {
                low = middle;
            } else {
                high = middle;
            }
        }
        let rgb = linear(low, chroma, hue);
        if chroma < 0.002 || rgb.iter().all(|v| (-0.001..=1.001).contains(v)) {
            let [r, g, b] = rgb.map(encode);
            return Color32::from_rgb(r, g, b);
        }
        chroma *= 0.92;
    }
}

/// OKLCH to linear sRGB. <https://bottosson.github.io/posts/oklab/>
fn linear(lightness: f64, chroma: f64, hue: f64) -> [f64; 3] {
    let (sin, cos) = hue.to_radians().sin_cos();
    let (a, b) = (chroma * cos, chroma * sin);
    let l = (lightness + 0.396_337_777_4 * a + 0.215_803_757_3 * b).powi(3);
    let m = (lightness - 0.105_561_345_8 * a - 0.063_854_172_8 * b).powi(3);
    let s = (lightness - 0.089_484_177_5 * a - 1.291_485_548_0 * b).powi(3);
    [
        4.076_741_662_1 * l - 3.307_711_591_3 * m + 0.230_969_929_2 * s,
        -1.268_438_004_6 * l + 2.609_757_401_1 * m - 0.341_319_396_5 * s,
        -0.004_196_086_3 * l - 0.703_418_614_7 * m + 1.707_614_701_0 * s,
    ]
}

fn luminance([r, g, b]: [f64; 3]) -> f64 {
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

fn encode(value: f64) -> u8 {
    let value = value.clamp(0.0, 1.0);
    let encoded = if value <= 0.003_130_8 {
        value * 12.92
    } else {
        1.055 * value.powf(1.0 / 2.4) - 0.055
    };
    (encoded * 255.0).round() as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Contrast from WCAG 2.
    fn contrast(a: Color32, b: Color32) -> f64 {
        let channel = |v: u8| {
            let v = f64::from(v) / 255.0;
            if v <= 0.040_45 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        let light = |c: Color32| luminance([channel(c.r()), channel(c.g()), channel(c.b())]);
        let (a, b) = (light(a), light(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    fn schemes() -> impl Iterator<Item = (Accent, &'static Scheme)> {
        Accent::ALL.into_iter().flat_map(|accent| {
            [
                (accent, scheme(accent, false)),
                (accent, scheme(accent, true)),
            ]
        })
    }

    fn surfaces(scheme: &Scheme) -> [Color32; 6] {
        [
            scheme.surface,
            scheme.container_lowest,
            scheme.container_low,
            scheme.container,
            scheme.container_high,
            scheme.container_highest,
        ]
    }

    #[test]
    fn every_status_color_is_readable() {
        for (accent, scheme) in schemes() {
            for tone in Tone::ALL {
                let ink = tone.ink(scheme);
                for back in surfaces(scheme).into_iter().chain([tone.fill(scheme)]) {
                    let ratio = contrast(ink, back);
                    assert!(ratio >= 4.5, "{accent:?} {tone:?} {}: {ratio}", scheme.dark);
                }
                let (back, front) = tone.solid(scheme);
                assert!(contrast(back, front) >= 4.5, "{accent:?} {tone:?}");
            }
        }
    }

    #[test]
    fn text_is_readable() {
        for (accent, scheme) in schemes() {
            for back in surfaces(scheme) {
                assert!(contrast(scheme.on_surface, back) >= 7.0, "{accent:?}");
                assert!(
                    contrast(scheme.on_surface_variant, back) >= 4.5,
                    "{accent:?}"
                );
                assert!(contrast(scheme.primary, back) >= 4.5, "{accent:?}");
                // Borders and switches that are off.
                assert!(contrast(scheme.outline, back) >= 3.0, "{accent:?}");
            }
            for (back, front) in [
                (scheme.primary, scheme.on_primary),
                (scheme.primary_container, scheme.on_primary_container),
                (scheme.secondary_container, scheme.on_secondary_container),
                (scheme.tertiary_container, scheme.on_tertiary_container),
            ] {
                assert!(contrast(back, front) >= 4.5, "{accent:?}");
            }
        }
    }

    #[test]
    fn white_and_black_are_exact() {
        assert_eq!(tonal(258.0, 0.15, 100.0), Color32::WHITE);
        assert_eq!(tonal(258.0, 0.15, 0.0), Color32::BLACK);
    }
}
