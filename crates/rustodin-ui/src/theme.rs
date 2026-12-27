//! Colors, fonts and spacing.
//!
//! The light theme keeps the grey panels, white fields and blue highlight that
//! Odin users know. Every status color comes with an icon and a text.

use std::sync::Arc;

use eframe::egui::{
    self, Color32, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, RichText, Stroke,
    TextStyle, Theme, ThemePreference, Visuals, vec2,
};
use rustodin_storage::Theme as Preference;

/// The meaning of a color, never the color itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Tone {
    /// Connected.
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
    /// Background of a status field.
    pub(crate) const fn fill(self, dark: bool) -> Color32 {
        let [light_fill, dark_fill] = match self {
            Self::Blue => [0x00CF_E8FC, 0x0014_3A5C],
            Self::Green => [0x00C9_F0D2, 0x0014_472A],
            Self::Amber => [0x00FF_EDB8, 0x0052_3D0A],
            Self::Red => [0x00FF_D6D4, 0x0060_1F1F],
            Self::Grey => [0x00E3_E5E8, 0x002B_3039],
            Self::Violet => [0x00E4_DAFC, 0x003A_2B66],
        };
        color(if dark { dark_fill } else { light_fill })
    }

    /// Text and icons in this tone, readable on panels and on [`Tone::fill`].
    pub(crate) const fn ink(self, dark: bool) -> Color32 {
        let [light_ink, dark_ink] = match self {
            Self::Blue => [0x0000_4E8C, 0x008C_CBFF],
            Self::Green => [0x000B_5E28, 0x0076_DE96],
            Self::Amber => [0x006E_4900, 0x00FF_CF66],
            Self::Red => [0x009B_1313, 0x00FF_A19C],
            Self::Grey => [0x0050_5964, 0x00A9_B2BF],
            Self::Violet => [0x0053_2BB0, 0x00C4_B0FF],
        };
        color(if dark { dark_ink } else { light_ink })
    }
}

const fn color(rgb: u32) -> Color32 {
    let [_, r, g, b] = rgb.to_be_bytes();
    Color32::from_rgb(r, g, b)
}

const BOLD: &str = "bold";

pub(crate) fn bold(text: impl Into<String>) -> RichText {
    RichText::new(text).family(FontFamily::Name(BOLD.into()))
}

/// Applies fonts and both themes. Called once.
pub(crate) fn install(ctx: &egui::Context) {
    ctx.set_fonts(fonts());
    ctx.style_mut_of(Theme::Light, |style| {
        style.visuals = light();
        spacing(style);
    });
    ctx.style_mut_of(Theme::Dark, |style| {
        style.visuals = dark();
        spacing(style);
    });
}

pub(crate) fn select(ctx: &egui::Context, preference: Preference, scale: f32) {
    ctx.set_theme(match preference {
        Preference::System => ThemePreference::System,
        Preference::Light => ThemePreference::Light,
        Preference::Dark => ThemePreference::Dark,
    });
    if (ctx.zoom_factor() - scale).abs() > 0.001 {
        ctx.set_zoom_factor(scale);
    }
}

fn fonts() -> FontDefinitions {
    let mut fonts = FontDefinitions::default();
    let mut add = |name: &str, bytes: &'static [u8]| {
        fonts
            .font_data
            .insert(name.to_owned(), Arc::new(FontData::from_static(bytes)));
    };
    add(
        "noto",
        include_bytes!("../../../assets/fonts/NotoSans-Regular.ttf"),
    );
    add(
        "noto-bold",
        include_bytes!("../../../assets/fonts/NotoSans-Bold.ttf"),
    );
    // The fonts of egui stay behind as a source of icons and symbols.
    let mut fallback = fonts
        .families
        .get(&FontFamily::Proportional)
        .cloned()
        .unwrap_or_default();
    fallback.push("Hack".to_owned());
    let with = |first: &str| {
        let mut list = vec![first.to_owned()];
        list.extend(fallback.iter().cloned());
        list
    };
    fonts
        .families
        .insert(FontFamily::Name(BOLD.into()), with("noto-bold"));
    fonts
        .families
        .insert(FontFamily::Proportional, with("noto"));
    if let Some(mono) = fonts.families.get_mut(&FontFamily::Monospace) {
        mono.push("noto".to_owned());
    }
    fonts
}

fn spacing(style: &mut egui::Style) {
    style.text_styles = [
        (TextStyle::Small, FontId::proportional(11.0)),
        (TextStyle::Body, FontId::proportional(13.0)),
        (TextStyle::Button, FontId::proportional(13.0)),
        (TextStyle::Monospace, FontId::monospace(12.0)),
        (
            TextStyle::Heading,
            FontId::new(17.0, FontFamily::Name(BOLD.into())),
        ),
    ]
    .into();
    style.spacing.item_spacing = vec2(6.0, 5.0);
    style.spacing.button_padding = vec2(9.0, 4.0);
    style.spacing.interact_size.y = 24.0;
    style.spacing.combo_width = 80.0;
    style.spacing.tooltip_width = 360.0;
    style.animation_time = 0.12;
}

struct Colors {
    panel: u32,
    field: u32,
    raised: u32,
    border: u32,
    button: u32,
    hover: u32,
    press: u32,
    accent: u32,
    text: u32,
    strong: u32,
    weak: u32,
    link: u32,
}

fn light() -> Visuals {
    build(
        Visuals::light(),
        &Colors {
            panel: 0x00F0_F0F0,
            field: 0x00FF_FFFF,
            raised: 0x00FA_FAFA,
            border: 0x00B4_B8BE,
            button: 0x00E4_E5E7,
            hover: 0x00E0_EEFB,
            press: 0x00C7_E0F7,
            accent: 0x0000_67B8,
            text: 0x001F_2328,
            strong: 0x0000_0000,
            weak: 0x0055_5D67,
            link: 0x0000_56A0,
        },
    )
}

fn dark() -> Visuals {
    build(
        Visuals::dark(),
        &Colors {
            panel: 0x001B_1F27,
            field: 0x0011_141A,
            raised: 0x0022_2731,
            border: 0x0041_4957,
            button: 0x002D_3440,
            hover: 0x0033_4258,
            press: 0x0028_507A,
            accent: 0x004C_A9F0,
            text: 0x00DC_E1E8,
            strong: 0x00FF_FFFF,
            weak: 0x009A_A5B4,
            link: 0x0079_BFFF,
        },
    )
}

fn build(mut visuals: Visuals, colors: &Colors) -> Visuals {
    let line = |rgb: u32| Stroke::new(1.0, color(rgb));
    let radius = CornerRadius::same(3);
    visuals.panel_fill = color(colors.panel);
    visuals.window_fill = color(colors.raised);
    visuals.window_stroke = line(colors.border);
    visuals.window_corner_radius = CornerRadius::same(5);
    visuals.menu_corner_radius = CornerRadius::same(4);
    visuals.extreme_bg_color = color(colors.field);
    visuals.text_edit_bg_color = Some(color(colors.field));
    visuals.faint_bg_color = color(colors.raised);
    visuals.weak_text_color = Some(color(colors.weak));
    visuals.hyperlink_color = color(colors.link);
    visuals.selection.bg_fill = color(colors.press);
    visuals.selection.stroke = line(colors.strong);

    let widgets = &mut visuals.widgets;
    widgets.noninteractive.bg_stroke = line(colors.border);
    widgets.noninteractive.fg_stroke = line(colors.text);
    widgets.noninteractive.corner_radius = radius;
    for (state, fill, border, text) in [
        (
            &mut widgets.inactive,
            colors.button,
            colors.border,
            colors.text,
        ),
        (
            &mut widgets.hovered,
            colors.hover,
            colors.accent,
            colors.strong,
        ),
        (
            &mut widgets.active,
            colors.press,
            colors.accent,
            colors.strong,
        ),
        (
            &mut widgets.open,
            colors.hover,
            colors.accent,
            colors.strong,
        ),
    ] {
        state.bg_fill = color(fill);
        state.weak_bg_fill = color(fill);
        state.bg_stroke = line(border);
        state.fg_stroke = line(text);
        state.corner_radius = radius;
        state.expansion = 0.0;
    }
    visuals
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Relative luminance from WCAG 2.
    fn luminance(color: Color32) -> f32 {
        let channel = |v: u8| {
            let v = f32::from(v) / 255.0;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * channel(color.r()) + 0.7152 * channel(color.g()) + 0.0722 * channel(color.b())
    }

    fn contrast(a: Color32, b: Color32) -> f32 {
        let (a, b) = (luminance(a), luminance(b));
        (a.max(b) + 0.05) / (a.min(b) + 0.05)
    }

    #[test]
    fn every_status_color_is_readable() {
        for dark_mode in [false, true] {
            let visuals = if dark_mode { dark() } else { light() };
            for tone in [
                Tone::Blue,
                Tone::Green,
                Tone::Amber,
                Tone::Red,
                Tone::Grey,
                Tone::Violet,
            ] {
                let ink = tone.ink(dark_mode);
                for back in [
                    tone.fill(dark_mode),
                    visuals.panel_fill,
                    visuals.extreme_bg_color,
                ] {
                    assert!(
                        contrast(ink, back) >= 4.5,
                        "{tone:?} dark={dark_mode}: {}",
                        contrast(ink, back)
                    );
                }
            }
        }
    }

    #[test]
    fn text_is_readable() {
        for visuals in [light(), dark()] {
            for back in [
                visuals.panel_fill,
                visuals.extreme_bg_color,
                visuals.window_fill,
            ] {
                assert!(contrast(visuals.text_color(), back) >= 7.0);
                assert!(contrast(visuals.weak_text_color(), back) >= 4.5);
                assert!(contrast(visuals.hyperlink_color, back) >= 4.5);
            }
        }
    }
}
