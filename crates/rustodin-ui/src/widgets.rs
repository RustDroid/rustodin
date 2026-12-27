//! Small pieces shared by the views.

use eframe::egui::{
    self, Align, Align2, Button, Color32, CornerRadius, FontId, Frame, Layout, Margin, Rect,
    Response, RichText, Sense, Stroke, StrokeKind, TextStyle, Ui, Vec2, pos2, vec2,
};
use rustodin_core::{Confidence, Lang, Sourced};

use crate::theme::{Tone, bold};

/// Icons, all present in the embedded fonts.
pub(crate) mod icon {
    pub(crate) const OK: &str = "✔";
    pub(crate) const FAIL: &str = "✖";
    pub(crate) const WARNING: &str = "⚠";
    pub(crate) const INFO: &str = "ℹ";
    pub(crate) const UNKNOWN: &str = "❓";
    pub(crate) const SEARCH: &str = "🔍";
    pub(crate) const FOLDER: &str = "🗁";
    pub(crate) const SAVE: &str = "💾";
    pub(crate) const COPY: &str = "📋";
    pub(crate) const TRASH: &str = "🗑";
    pub(crate) const START: &str = "▶";
    pub(crate) const STOP: &str = "⏹";
    pub(crate) const RESET: &str = "⟲";
    pub(crate) const REFRESH: &str = "⟳";
    pub(crate) const SIMULATE: &str = "🔬";
    pub(crate) const PHONE: &str = "📱";
    pub(crate) const PLUG: &str = "🔌";
    pub(crate) const BOOK: &str = "📖";
    pub(crate) const GEAR: &str = "⚙";
    pub(crate) const TOOLS: &str = "🛠";
    pub(crate) const STAR: &str = "★";
    pub(crate) const STAR_EMPTY: &str = "☆";
    pub(crate) const LOCK: &str = "🔒";
    pub(crate) const CLOCK: &str = "⏱";
    pub(crate) const UP: &str = "⬆";
    pub(crate) const DOWN: &str = "⬇";
    pub(crate) const DOT: &str = "●";
    pub(crate) const CLOSE: &str = "✖";
    pub(crate) const TIP: &str = "💡";
    pub(crate) const STOP_SIGN: &str = "⛔";
}

pub(crate) fn is_dark(ui: &Ui) -> bool {
    ui.visuals().dark_mode
}

/// A titled box, like the group boxes of the original program.
pub(crate) fn group<R>(ui: &mut Ui, title: &str, content: impl FnOnce(&mut Ui) -> R) -> R {
    let stroke = ui.visuals().widgets.noninteractive.bg_stroke;
    Frame::new()
        .stroke(stroke)
        .fill(ui.visuals().window_fill)
        .corner_radius(CornerRadius::same(4))
        .inner_margin(Margin::symmetric(9, 7))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            if !title.is_empty() {
                ui.label(bold(title).size(12.5));
            }
            content(ui)
        })
        .inner
}

/// A labelled field of the status strip.
pub(crate) fn status_field(
    ui: &mut Ui,
    width: f32,
    label: &str,
    tone: Tone,
    icon: &str,
    text: &str,
) -> Response {
    status_field_with(ui, width, label, tone, icon, text, None)
}

/// `progress` paints the background from left to right.
pub(crate) fn status_field_with(
    ui: &mut Ui,
    width: f32,
    label: &str,
    tone: Tone,
    icon: &str,
    text: &str,
    progress: Option<f32>,
) -> Response {
    const LABEL: f32 = 15.0;
    const FIELD: f32 = 30.0;
    let (rect, response) = ui.allocate_exact_size(vec2(width, LABEL + FIELD), Sense::hover());
    let dark = is_dark(ui);
    let painter = ui.painter_at(rect);
    painter.text(
        rect.left_top(),
        Align2::LEFT_TOP,
        label,
        FontId::proportional(11.0),
        ui.visuals().weak_text_color(),
    );

    let field = Rect::from_min_max(pos2(rect.left(), rect.top() + LABEL), rect.max);
    let radius = CornerRadius::same(3);
    let back = if progress.is_some() {
        ui.visuals().extreme_bg_color
    } else {
        tone.fill(dark)
    };
    painter.rect_filled(field, radius, back);
    if let Some(fraction) = progress {
        let done = Rect::from_min_size(
            field.min,
            vec2(field.width() * fraction.clamp(0.0, 1.0), field.height()),
        );
        painter.rect_filled(done, radius, tone.fill(dark));
    }
    let border = ui.visuals().widgets.noninteractive.bg_stroke;
    painter.rect_stroke(field, radius, border, StrokeKind::Inside);

    let content = if icon.is_empty() {
        text.to_owned()
    } else {
        format!("{icon}  {text}")
    };
    let font = FontId::new(13.5, egui::FontFamily::Name("bold".into()));
    let mut job = egui::text::LayoutJob::simple_singleline(content, font, tone.ink(dark));
    job.wrap = egui::text::TextWrapping::truncate_at_width(field.width() - 12.0);
    let galley = painter.layout_job(job);
    let at = Align2::CENTER_CENTER
        .align_size_within_rect(galley.size(), field)
        .min;
    painter.galley(at, galley, tone.ink(dark));

    let name = format!("{label}: {text}");
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, &name));
    response.on_hover_text(text)
}

/// Colored text with an icon.
pub(crate) fn toned(ui: &mut Ui, tone: Tone, icon: &str, text: &str) -> Response {
    let ink = tone.ink(is_dark(ui));
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 5.0;
        ui.label(RichText::new(icon).color(ink));
        ui.label(RichText::new(text).color(ink))
    })
    .inner
}

/// A colored box with a message, for things that must be read.
pub(crate) fn notice<R>(
    ui: &mut Ui,
    tone: Tone,
    icon: &str,
    content: impl FnOnce(&mut Ui) -> R,
) -> R {
    let dark = is_dark(ui);
    Frame::new()
        .fill(tone.fill(dark))
        .stroke(Stroke::new(1.0, tone.ink(dark).gamma_multiply(0.5)))
        .corner_radius(CornerRadius::same(4))
        .inner_margin(Margin::symmetric(9, 7))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_top(|ui| {
                ui.label(RichText::new(icon).color(tone.ink(dark)).size(15.0));
                ui.vertical(|ui| {
                    ui.visuals_mut().override_text_color = Some(tone.ink(dark));
                    content(ui)
                })
                .inner
            })
            .inner
        })
        .inner
}

/// One row of a two-column grid.
pub(crate) fn row(ui: &mut Ui, label: &str, value: impl Into<RichText>) -> Response {
    ui.label(RichText::new(label).color(ui.visuals().weak_text_color()));
    let response = ui.add(egui::Label::new(value.into()).wrap());
    ui.end_row();
    response
}

/// Button with an icon, a tooltip and, when disabled, the reason.
pub(crate) fn action(ui: &mut Ui, enabled: Result<(), &str>, text: &str, hint: &str) -> bool {
    let response = ui.add_enabled(enabled.is_ok(), Button::new(text));
    let response = if hint.is_empty() {
        response
    } else {
        response.on_hover_text(hint)
    };
    match enabled {
        Ok(()) => response.clicked(),
        Err(reason) => {
            response.on_disabled_hover_text(reason);
            false
        }
    }
}

/// Button with only an icon. Its name is the tooltip and what screen readers say.
pub(crate) fn icon_button(ui: &mut Ui, mark: &str, name: &str) -> Response {
    ui.scope(|ui| {
        ui.spacing_mut().button_padding.x = 3.0;
        ui.add(Button::new(mark).min_size(vec2(26.0, 26.0)))
    })
    .inner
    .on_hover_text(name)
    .accessible_name(name)
}

/// The large buttons of the bottom bar.
pub(crate) fn big_button(
    ui: &mut Ui,
    size: Vec2,
    enabled: bool,
    tone: Option<Tone>,
    text: &str,
) -> Response {
    let dark = is_dark(ui);
    let mut label = bold(text).size(14.0);
    let tone = tone.filter(|_| enabled);
    if let Some(tone) = tone {
        label = label.color(tone.ink(dark));
    }
    let mut button = Button::new(label).min_size(size);
    if let Some(tone) = tone {
        button = button
            .fill(tone.fill(dark))
            .stroke(Stroke::new(1.0, tone.ink(dark)));
    }
    ui.add_enabled(enabled, button)
}

/// Small dot whose tooltip tells where a value came from.
pub(crate) fn origin<T>(ui: &mut Ui, lang: Lang, value: &Sourced<T>) {
    let tone = match value.confidence {
        Confidence::High => Tone::Green,
        Confidence::Medium => Tone::Amber,
        Confidence::Low => Tone::Grey,
    };
    let text = format!(
        "{} · {}",
        lang.t(value.source.key()),
        lang.t(value.confidence.key())
    );
    ui.label(
        RichText::new(icon::DOT)
            .size(9.0)
            .color(tone.ink(is_dark(ui))),
    )
    .on_hover_text(&text)
    .accessible_name(text);
}

/// Horizontal tabs with an underline.
pub(crate) fn tabs<T: Copy + PartialEq>(ui: &mut Ui, selected: &mut T, all: &[(T, &str)]) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 2.0;
        for (tab, text) in all {
            let active = *selected == *tab;
            let label = if active {
                bold(*text)
            } else {
                RichText::new(*text)
            };
            let response = ui.add(Button::selectable(active, label));
            if active {
                let rect = response.rect;
                let color = ui.visuals().widgets.hovered.bg_stroke.color;
                ui.painter()
                    .hline(rect.x_range(), rect.bottom(), Stroke::new(2.0, color));
            }
            if response.clicked() {
                *selected = *tab;
            }
        }
    });
}

/// Something to say when a list is empty.
pub(crate) fn empty(ui: &mut Ui, text: &str) {
    ui.add_space(14.0);
    ui.vertical_centered(|ui| ui.weak(text));
    ui.add_space(14.0);
}

/// Speed over time.
pub(crate) fn speed_graph(ui: &mut Ui, samples: &[(f32, f32)], label: &str) {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 58.0), Sense::hover());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Label, true, label));
    let painter = ui.painter_at(rect);
    painter.rect(
        rect,
        CornerRadius::same(3),
        ui.visuals().extreme_bg_color,
        ui.visuals().widgets.noninteractive.bg_stroke,
        StrokeKind::Inside,
    );
    let (Some(first), Some(last)) = (samples.first(), samples.last()) else {
        return;
    };
    let top = samples.iter().map(|s| s.1).fold(1.0, f32::max) * 1.15;
    let span = (last.0 - first.0).max(0.001);
    let inner = rect.shrink(4.0);
    let points: Vec<_> = samples
        .iter()
        .map(|(time, speed)| {
            pos2(
                inner.left() + (time - first.0) / span * inner.width(),
                inner.bottom() - speed / top * inner.height(),
            )
        })
        .collect();
    let ink = Tone::Blue.ink(is_dark(ui));
    painter.line(points, Stroke::new(1.5, ink));
    painter.text(
        rect.right_top() + vec2(-6.0, 4.0),
        Align2::RIGHT_TOP,
        label,
        FontId::proportional(11.0),
        ui.visuals().weak_text_color(),
    );
}

/// Buttons aligned to the right, in reading order.
pub(crate) fn footer<R>(ui: &mut Ui, content: impl FnOnce(&mut Ui) -> R) -> R {
    ui.add_space(6.0);
    // A plain right-to-left layout would take all the height that is left.
    let size = vec2(ui.available_width(), 28.0);
    ui.allocate_ui_with_layout(size, Layout::right_to_left(Align::Center), content)
        .inner
}

/// One-line label that shows the whole text when hovered.
pub(crate) fn truncated(ui: &mut Ui, text: impl Into<RichText>, full: &str) -> Response {
    ui.add(egui::Label::new(text.into()).truncate())
        .on_hover_text(full)
}

pub(crate) fn mono(text: impl Into<String>) -> RichText {
    RichText::new(text).text_style(TextStyle::Monospace)
}

pub(crate) fn tinted(text: impl Into<String>, color: Color32) -> RichText {
    RichText::new(text).color(color)
}
