//! Fonts, shapes and spacing, in the way of Material 3 Expressive: pills that
//! get squarer while they are pressed, large titles and surfaces without lines.
//!
//! Every status color comes with an icon and a text.

use std::sync::Arc;

use eframe::egui::{
    self, Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Id,
    RichText, Shadow, Stroke, TextStyle, Theme, ThemePreference, Visuals, style::ScrollAnimation,
    vec2,
};
use rustodin_storage::{Accent, Settings, Theme as Preference};

use crate::motion;
pub(crate) use crate::palette::{Scheme, Tone, scheme, swatch};

/// Half of the height of any control.
pub(crate) const PILL: CornerRadius = CornerRadius::same(255);
const PRESSED: CornerRadius = CornerRadius::same(9);

const BOLD: &str = "bold";

pub(crate) fn bold(text: impl Into<String>) -> RichText {
    RichText::new(text).family(FontFamily::Name(BOLD.into()))
}

pub(crate) fn bold_font(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(BOLD.into()))
}

/// Applies the fonts. Called once.
pub(crate) fn install(ctx: &Context) {
    ctx.set_fonts(fonts());
}

/// Applies what the user chose.
pub(crate) fn select(ctx: &Context, settings: &Settings) {
    motion::select(ctx, settings.animations, settings.motion_blur);
    let time = if settings.animations { 0.15 } else { 0.0 };
    if ctx.global_style().animation_time != time {
        ctx.all_styles_mut(|style| {
            style.animation_time = time;
            style.scroll_animation = if settings.animations {
                ScrollAnimation::default()
            } else {
                ScrollAnimation::none()
            };
        });
    }
    ctx.set_theme(match settings.theme {
        Preference::System => ThemePreference::System,
        Preference::Light => ThemePreference::Light,
        Preference::Dark => ThemePreference::Dark,
    });
    let id = Id::unique("accent");
    if ctx.data(|d| d.get_temp::<Accent>(id)) != Some(settings.accent) {
        ctx.data_mut(|d| d.insert_temp(id, settings.accent));
        for (theme, dark) in [(Theme::Light, false), (Theme::Dark, true)] {
            ctx.style_mut_of(theme, |style| {
                style.visuals = visuals(scheme(settings.accent, dark));
                spacing(style);
            });
        }
    }
    if (ctx.zoom_factor() - settings.scale).abs() > 0.001 {
        ctx.set_zoom_factor(settings.scale);
    }
}

/// The colors in use.
pub(crate) fn colors(ui: &egui::Ui) -> &'static Scheme {
    let (accent, dark) = look(ui);
    scheme(accent, dark)
}

/// What the colors are made from.
pub(crate) fn look(ui: &egui::Ui) -> (Accent, bool) {
    let accent = ui.data(|d| d.get_temp::<Accent>(Id::unique("accent")));
    (accent.unwrap_or_default(), ui.visuals().dark_mode)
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
    add(
        "icons",
        include_bytes!("../../../assets/fonts/MaterialSymbols-Rustodin.ttf"),
    );
    // The fonts of egui stay behind as a source of symbols.
    let mut fallback = vec!["icons".to_owned()];
    fallback.extend(
        fonts
            .families
            .get(&FontFamily::Proportional)
            .cloned()
            .unwrap_or_default(),
    );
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
        mono.extend(["noto".to_owned(), "icons".to_owned()]);
    }
    fonts
}

fn spacing(style: &mut egui::Style) {
    style.text_styles = [
        (TextStyle::Small, FontId::proportional(11.5)),
        (TextStyle::Body, FontId::proportional(13.5)),
        (TextStyle::Button, FontId::proportional(13.5)),
        (TextStyle::Monospace, FontId::monospace(12.0)),
        (TextStyle::Heading, bold_font(20.0)),
    ]
    .into();
    style.spacing.item_spacing = vec2(8.0, 6.0);
    style.spacing.button_padding = vec2(14.0, 6.0);
    style.spacing.interact_size.y = 30.0;
    style.spacing.combo_width = 90.0;
    style.spacing.tooltip_width = 360.0;
    style.spacing.menu_margin = egui::Margin::same(8);
    style.spacing.scroll = egui::style::ScrollStyle::thin();
}

fn visuals(scheme: &Scheme) -> Visuals {
    let mut visuals = if scheme.dark {
        Visuals::dark()
    } else {
        Visuals::light()
    };
    let line = |color: Color32| Stroke::new(1.0, color);
    let shadow = |blur, alpha| Shadow {
        offset: [0, 3],
        blur,
        spread: 0,
        color: Color32::from_black_alpha(alpha),
    };
    visuals.panel_fill = scheme.page();
    visuals.window_fill = scheme.dialog();
    visuals.window_stroke = Stroke::NONE;
    visuals.window_corner_radius = CornerRadius::same(28);
    visuals.menu_corner_radius = CornerRadius::same(18);
    visuals.window_shadow = shadow(24, 60);
    visuals.popup_shadow = shadow(12, 50);
    visuals.extreme_bg_color = scheme.field();
    visuals.text_edit_bg_color = Some(scheme.field());
    visuals.faint_bg_color = if scheme.dark {
        scheme.container_high
    } else {
        scheme.container_low
    };
    visuals.weak_text_color = Some(scheme.on_surface_variant);
    visuals.hyperlink_color = scheme.primary;
    visuals.selection.bg_fill = scheme.secondary_container;
    visuals.selection.stroke = line(scheme.on_secondary_container);

    let widgets = &mut visuals.widgets;
    widgets.noninteractive.bg_fill = scheme.container;
    widgets.noninteractive.weak_bg_fill = scheme.container;
    widgets.noninteractive.bg_stroke = line(scheme.outline_variant);
    widgets.noninteractive.fg_stroke = line(scheme.on_surface);
    widgets.noninteractive.corner_radius = CornerRadius::same(12);
    let (back, front) = (scheme.secondary_container, scheme.on_secondary_container);
    paint(widgets, back, front);
    visuals
}

/// Gives the controls a color. The state layers of Material are the color of
/// the text over the background, at 8% and at 12%.
pub(crate) fn paint(widgets: &mut egui::style::Widgets, back: Color32, front: Color32) {
    let over = |amount: f32| back.lerp_to_gamma(front, amount);
    for (state, fill, radius) in [
        (&mut widgets.inactive, back, PILL),
        (&mut widgets.hovered, over(0.08), PILL),
        (&mut widgets.active, over(0.14), PRESSED),
        (&mut widgets.open, over(0.12), CornerRadius::same(14)),
    ] {
        state.bg_fill = fill;
        state.weak_bg_fill = fill;
        state.bg_stroke = Stroke::NONE;
        state.fg_stroke = Stroke::new(1.0, front);
        state.corner_radius = radius;
        state.expansion = 0.0;
    }
}
