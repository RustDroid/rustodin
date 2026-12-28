//! Small pieces shared by the views.

use std::f32::consts::TAU;
use std::time::Duration;

use eframe::egui::{
    self, Align, Align2, Button, Color32, CornerRadius, FontId, Frame, Id, Label, Layout, Margin,
    Painter, Pos2, Rect, Response, RichText, Role, Sense, Stroke, StrokeKind, TextEdit, TextStyle,
    Ui, Vec2, WidgetInfo, pos2, vec2,
};
use rustodin_core::{Confidence, Lang, Sourced};

pub(crate) use crate::icon;
use crate::motion::{self, Spring};
use crate::theme::{PILL, Scheme, Tone, bold, bold_font, colors, paint};

/// How much a button asks for attention.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Look {
    /// The next step. One for each screen.
    Filled,
    /// Everything else.
    Tonal,
    /// Something of little weight, without a background.
    Text,
    /// Filled, with the color of what it does.
    Solid(Tone),
}

impl Look {
    /// The background and what is on it.
    fn colors(self, scheme: &Scheme) -> (Color32, Color32) {
        match self {
            Self::Filled => (scheme.primary, scheme.on_primary),
            Self::Tonal => (scheme.secondary_container, scheme.on_secondary_container),
            Self::Text => (Color32::TRANSPARENT, scheme.primary),
            Self::Solid(tone) => tone.solid(scheme),
        }
    }
}

/// Adds a button with another look, without a new area, so that it still wraps
/// with its neighbors.
fn looking(ui: &mut Ui, look: Look, enabled: bool, button: Button<'_>) -> Response {
    let (back, front) = look.colors(colors(ui));
    let (fill, shape) = touched(ui, back, front);
    let button = button.fill(fill).corner_radius(shape);
    if look == Look::Tonal {
        return ui.add_enabled(enabled, button);
    }
    let before = ui.visuals().widgets.clone();
    paint(&mut ui.visuals_mut().widgets, back, front);
    let response = ui.add_enabled(enabled, button);
    ui.visuals_mut().widgets = before;
    response
}

/// The color and the shape of the button that is added next. They follow the
/// pointer: a pill gets squarer while it is pressed, and springs back.
fn touched(ui: &Ui, back: Color32, front: Color32) -> (Color32, CornerRadius) {
    const SQUARE: f32 = 9.0;
    let id = ui.next_auto_id();
    let Some(last) = ui.ctx().read_response(id) else {
        return (back, PILL);
    };
    let down = last.is_pointer_button_down_on() || last.has_focus() || last.clicked();
    let over = down || last.hovered();
    let press = motion::switched(ui.ctx(), id.with("press"), down, Spring::FAST);
    let hover = motion::switched(ui.ctx(), id.with("hover"), over, Spring::EFFECTS);
    let front_part = 0.08 * hover + 0.06 * press.clamp(0.0, 1.0);
    let shape = if press == 0.0 {
        PILL
    } else {
        let half = last.rect.height() / 2.0;
        let radius = egui::lerp(half..=SQUARE.min(half), press);
        CornerRadius::same(radius.clamp(4.0, half.max(4.0)) as u8)
    };
    (back.lerp_to_gamma(front, front_part), shape)
}

/// Button with an icon. Screen readers only get the text.
pub(crate) fn button(ui: &mut Ui, look: Look, mark: &str, text: &str) -> Response {
    button_if(ui, true, look, mark, text)
}

pub(crate) fn button_if(
    ui: &mut Ui,
    enabled: bool,
    look: Look,
    mark: &str,
    text: &str,
) -> Response {
    sized_button(ui, Vec2::ZERO, enabled, look, mark, text)
}

/// `size` is the smallest one.
pub(crate) fn sized_button(
    ui: &mut Ui,
    size: Vec2,
    enabled: bool,
    look: Look,
    mark: &str,
    text: &str,
) -> Response {
    let large = size.y > 36.0;
    let label = match look {
        Look::Tonal if !large => RichText::new(text),
        _ => bold(text),
    };
    let button = if mark.is_empty() {
        Button::new(label)
    } else if large {
        Button::new((RichText::new(mark).size(17.0), label.size(15.0)))
    } else {
        Button::new((mark, label))
    };
    looking(ui, look, enabled, button.min_size(size)).accessible_name(text)
}

/// Button that says why it is disabled.
pub(crate) fn action(
    ui: &mut Ui,
    enabled: Result<(), &str>,
    mark: &str,
    text: &str,
    hint: &str,
) -> bool {
    let response = button_if(ui, enabled.is_ok(), Look::Tonal, mark, text);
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
    let padding = ui.spacing().button_padding;
    ui.spacing_mut().button_padding = vec2(5.0, 4.0);
    let button = Button::new(RichText::new(mark).size(15.0)).min_size(vec2(30.0, 30.0));
    let response = looking(ui, Look::Text, true, button);
    ui.spacing_mut().button_padding = padding;
    response.on_hover_text(name).accessible_name(name)
}

/// A card with a title.
pub(crate) fn group<R>(ui: &mut Ui, title: &str, content: impl FnOnce(&mut Ui) -> R) -> R {
    let fill = colors(ui).card();
    card(ui, fill, |ui| {
        if !title.is_empty() {
            ui.label(bold(title).size(15.0));
            ui.add_space(1.0);
        }
        content(ui)
    })
}

pub(crate) fn card<R>(ui: &mut Ui, fill: Color32, content: impl FnOnce(&mut Ui) -> R) -> R {
    let frame = Frame::new()
        .fill(fill)
        .corner_radius(CornerRadius::same(22))
        .inner_margin(Margin::symmetric(16, 13));
    motion::group(ui, None, |ui| {
        frame
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                // Inside columns, egui would stretch the spaces of each line.
                ui.with_layout(Layout::top_down(Align::Min), content).inner
            })
            .inner
    })
}

/// A state in one pill: `label` is only for screen readers and for the tooltip.
pub(crate) fn chip(ui: &mut Ui, label: &str, tone: Tone, mark: &str, text: &str) -> Response {
    let scheme = colors(ui);
    let ink = tone.ink(scheme);
    let limit = ui.available_width().clamp(40.0, 260.0);
    let mut job = egui::text::LayoutJob::default();
    let format = |font| egui::text::TextFormat::simple(font, ink);
    job.append(mark, 0.0, format(FontId::proportional(14.0)));
    job.append(text, 6.0, format(bold_font(13.5)));
    job.wrap = egui::text::TextWrapping::truncate_at_width(limit - 24.0);
    let galley = ui.painter().layout_job(job);
    let size = vec2(galley.size().x + 24.0, 32.0);
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    let from = motion::mark(ui);
    ui.painter().rect_filled(rect, PILL, tone.fill(scheme));
    let at = Align2::CENTER_CENTER
        .align_size_within_rect(galley.size(), rect)
        .min;
    ui.painter().galley(at, galley, ink);
    let jump = motion::pop(ui.ctx(), Id::unique("chip").with(label), text);
    motion::zoom_since(ui, from, rect.center(), jump);
    let name = format!("{label}: {text}");
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &name));
    response.on_hover_text(name)
}

/// Colored text with an icon.
pub(crate) fn toned(ui: &mut Ui, tone: Tone, mark: &str, text: &str) -> Response {
    let ink = tone.ink(colors(ui));
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        ui.label(RichText::new(mark).color(ink));
        ui.vertical(|ui| ui.add(Label::new(RichText::new(text).color(ink)).wrap()))
            .inner
    })
    .inner
}

/// A colored box with a message, for things that must be read.
pub(crate) fn notice<R>(
    ui: &mut Ui,
    tone: Tone,
    mark: &str,
    content: impl FnOnce(&mut Ui) -> R,
) -> R {
    let scheme = colors(ui);
    let ink = tone.ink(scheme);
    Frame::new()
        .fill(tone.fill(scheme))
        .corner_radius(CornerRadius::same(16))
        .inner_margin(Margin::symmetric(13, 9))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_top(|ui| {
                ui.label(RichText::new(mark).color(ink).size(16.0));
                ui.vertical(|ui| {
                    ui.visuals_mut().override_text_color = Some(ink);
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
    let response = ui.add(Label::new(value.into()).wrap());
    ui.end_row();
    response
}

/// Text field with room for its round ends.
pub(crate) fn field(text: &mut String) -> TextEdit<'_> {
    TextEdit::singleline(text).margin(Margin::symmetric(13, 6))
}

/// A setting that takes effect at once: the text on the left, the switch on the
/// right.
pub(crate) fn switch(ui: &mut Ui, on: &mut bool, text: &str) -> Response {
    const TRACK: Vec2 = vec2(44.0, 26.0);
    let scheme = colors(ui);
    let width = ui.available_width();
    let galley = option_text(ui, text, width - TRACK.x - 14.0);
    let size = vec2(width, galley.size().y.max(TRACK.y) + 6.0);
    let (rect, response) = option_response(ui, size, Role::Switch, on, text);
    let how = motion::switched(ui.ctx(), response.id, *on, Spring::FAST);
    let color_part = how.clamp(0.0, 1.0);
    let at = pos2(rect.left(), rect.center().y - galley.size().y / 2.0);
    let painter = ui.painter();
    painter.galley(at, galley, scheme.on_surface);

    let track = Rect::from_center_size(pos2(rect.right() - TRACK.x / 2.0, rect.center().y), TRACK);
    painter.rect_filled(
        track,
        PILL,
        scheme.field().lerp_to_gamma(scheme.primary, color_part),
    );
    let border = scheme.outline.lerp_to_gamma(scheme.primary, color_part);
    painter.rect_stroke(track, PILL, Stroke::new(2.0, border), StrokeKind::Inside);
    let handle = pos2(
        egui::lerp((track.left() + 13.0)..=(track.right() - 13.0), how),
        track.center().y,
    );
    let color = scheme.outline.lerp_to_gamma(scheme.on_primary, color_part);
    // The handle grows when it is on, and more while it is pressed.
    let id = response.id.with("touch");
    let held = if response.is_pointer_button_down_on() {
        1.0
    } else {
        f32::from(u8::from(response.hovered())) * 0.4
    };
    let held = motion::follow(ui.ctx(), id, held, Spring::FAST);
    let radius = egui::lerp(6.5..=9.0, how) + egui::lerp(1.5..=1.0, color_part) * held;
    painter.circle_filled(handle, radius, color);
    if *on {
        painter.text(
            handle,
            Align2::CENTER_CENTER,
            icon::CHECK,
            FontId::proportional(10.0),
            scheme.primary.gamma_multiply(color_part),
        );
    }
    focus_ring(ui, &response, track);
    response
}

/// Something the user states or agrees with.
pub(crate) fn tick(ui: &mut Ui, on: &mut bool, text: &str) -> Response {
    const BOX: f32 = 20.0;
    let scheme = colors(ui);
    let galley = option_text(ui, text, ui.available_width() - BOX - 10.0);
    let size = vec2(BOX + 10.0 + galley.size().x, galley.size().y.max(BOX) + 6.0);
    let (rect, response) = option_response(ui, size, Role::CheckBox, on, text);
    let how = motion::switched(ui.ctx(), response.id, *on, Spring::FAST);
    let mark = Rect::from_center_size(
        pos2(rect.left() + BOX / 2.0, rect.center().y),
        vec2(BOX, BOX),
    );
    let painter = ui.painter();
    let radius = CornerRadius::same(6);
    if how < 1.0 {
        let line = Stroke::new(2.0, scheme.on_surface_variant);
        painter.rect_stroke(mark, radius, line, StrokeKind::Inside);
    }
    if how > 0.0 {
        let from = motion::mark(ui);
        painter.rect_filled(mark, radius, scheme.primary);
        let font = FontId::proportional(14.0);
        painter.text(
            mark.center(),
            Align2::CENTER_CENTER,
            icon::CHECK,
            font,
            scheme.on_primary,
        );
        motion::zoom_since(ui, from, mark.center(), how);
    }
    let at = pos2(mark.right() + 10.0, rect.center().y - galley.size().y / 2.0);
    painter.galley(at, galley, scheme.on_surface);
    focus_ring(ui, &response, mark);
    response
}

fn option_text(ui: &Ui, text: &str, width: f32) -> std::sync::Arc<egui::Galley> {
    let font = TextStyle::Body.resolve(ui.style());
    let ink = colors(ui).on_surface;
    ui.painter()
        .layout(text.to_owned(), font, ink, width.max(60.0))
}

fn option_response(
    ui: &mut Ui,
    size: Vec2,
    role: Role,
    on: &mut bool,
    text: &str,
) -> (Rect, Response) {
    let (rect, mut response) = ui.allocate_exact_size(size, Sense::click());
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let enabled = ui.is_enabled();
    response.widget_info(|| WidgetInfo::selected(role, enabled, *on, text));
    (rect, response)
}

fn focus_ring(ui: &Ui, response: &Response, rect: Rect) {
    if response.has_focus() {
        let line = Stroke::new(2.0, colors(ui).on_surface);
        ui.painter().rect_stroke(
            rect.expand(3.0),
            CornerRadius::same(12),
            line,
            StrokeKind::Outside,
        );
    }
}

/// Connected buttons, of which one is on.
pub(crate) fn tabs<T: Copy + PartialEq>(ui: &mut Ui, selected: &mut T, all: &[(T, &str)]) {
    let options: Vec<(T, &str, &str)> = all
        .iter()
        .map(|(value, text)| (*value, "", *text))
        .collect();
    segmented(ui, selected, &options);
}

/// The same with an icon for each one.
pub(crate) fn segmented<T: Copy + PartialEq>(
    ui: &mut Ui,
    selected: &mut T,
    all: &[(T, &str, &str)],
) {
    let scheme = colors(ui);
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = vec2(3.0, 3.0);
        let visuals = ui.visuals_mut();
        visuals.selection.bg_fill = scheme.primary;
        visuals.selection.stroke = Stroke::new(1.0, scheme.on_primary);
        for (index, (value, mark, text)) in all.iter().enumerate() {
            let active = *selected == *value;
            // The chosen one is a pill. The others touch each other.
            let id = ui.next_auto_id();
            let how = motion::switched(ui.ctx(), id.with("chosen"), active, Spring::FAST);
            let color_part = how.clamp(0.0, 1.0);
            let half = ui
                .ctx()
                .read_response(id)
                .map_or(15.0, |last| last.rect.height() / 2.0)
                .max(4.0);
            let end = |outer: bool| {
                if outer || how >= 1.0 {
                    255
                } else {
                    egui::lerp(8.0..=half, how).clamp(4.0, half) as u8
                }
            };
            let mix = |off: Color32, on| off.lerp_to_gamma(on, color_part);
            let back = mix(scheme.secondary_container, scheme.primary);
            let front = mix(scheme.on_secondary_container, scheme.on_primary);
            let (fill, _) = touched(ui, back, front);
            let (left, right) = (end(index == 0), end(index + 1 == all.len()));
            let radius = CornerRadius {
                nw: left,
                sw: left,
                ne: right,
                se: right,
            };
            let label = if active {
                bold(*text)
            } else {
                RichText::new(*text)
            };
            let button = if mark.is_empty() {
                Button::new(label)
            } else {
                Button::new((*mark, label))
            };
            let button = button.selected(active).corner_radius(radius).fill(fill);
            if ui.add(button).accessible_name(*text).clicked() {
                *selected = *value;
            }
        }
    });
}

/// A filter that is on or off, in the way of the chips of Material.
pub(crate) fn filter_chip(ui: &mut Ui, on: &mut bool, text: &str) -> Response {
    let scheme = colors(ui);
    let button = if *on {
        // The line keeps both states at the same size.
        Button::new((icon::CHECK, text))
            .fill(scheme.secondary_container)
            .stroke(Stroke::new(1.0, scheme.secondary_container))
    } else {
        Button::new(text)
            .fill(Color32::TRANSPARENT)
            .stroke(Stroke::new(1.0, scheme.outline_variant))
    };
    let mut response = ui.add(button.corner_radius(PILL));
    if response.clicked() {
        *on = !*on;
        response.mark_changed();
    }
    let active = *on;
    response.widget_info(|| WidgetInfo::selected(Role::Button, true, active, text));
    response
}

/// A name and its value. They go together to the next line.
pub(crate) fn fact_label(ui: &mut Ui, name: &str, value: &str) -> Response {
    let color = ui.visuals().text_color();
    let body = TextStyle::Body.resolve(ui.style());
    let mut job = egui::text::LayoutJob::default();
    let format = |font| egui::text::TextFormat::simple(font, color);
    let size = body.size;
    job.append(&format!("{name}:"), 0.0, format(body));
    job.append(value, 6.0, format(bold_font(size)));
    ui.add(Label::new(job).extend())
}

/// A title with a line below it, which can be centered next to an icon. What
/// does not fit is shortened.
pub(crate) fn two_lines(
    ui: &mut Ui,
    title: &str,
    size: f32,
    below: &str,
    ink: Color32,
) -> Response {
    let width = ui.available_width();
    let line = |text: &str, font| {
        let format = egui::text::TextFormat::simple(font, ink);
        let mut job = egui::text::LayoutJob::single_section(text.to_owned(), format);
        job.wrap = egui::text::TextWrapping::truncate_at_width(width);
        ui.painter().layout_job(job)
    };
    let (first, second) = (
        line(title, bold_font(size)),
        line(below, FontId::proportional(13.0)),
    );
    let size = vec2(
        first.size().x.max(second.size().x),
        first.size().y + second.size().y,
    );
    let (rect, response) = ui.allocate_exact_size(size, Sense::hover());
    let middle = rect.min + vec2(0.0, first.size().y);
    ui.painter().galley(rect.min, first, ink);
    ui.painter().galley(middle, second, ink);
    let whole = format!("{title} · {below}");
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &whole));
    response.on_hover_text(whole)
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
    let ink = tone.ink(colors(ui));
    ui.label(RichText::new(icon::DOT).size(9.0).color(ink))
        .on_hover_text(&text)
        .accessible_name(text);
}

/// Something to say when a list is empty.
pub(crate) fn empty(ui: &mut Ui, text: &str) {
    ui.add_space(14.0);
    ui.vertical_centered(|ui| ui.weak(text));
    ui.add_space(14.0);
}

/// Speed over time.
pub(crate) fn speed_graph(ui: &mut Ui, samples: &[(f32, f32)], label: &str) {
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 62.0), Sense::hover());
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, label));
    let scheme = colors(ui);
    let painter = ui.painter_at(rect);
    painter.rect_filled(rect, CornerRadius::same(14), scheme.field());
    let (Some(first), Some(last)) = (samples.first(), samples.last()) else {
        return;
    };
    let top = samples.iter().map(|s| s.1).fold(1.0, f32::max) * 1.15;
    let span = (last.0 - first.0).max(0.001);
    let inner = rect.shrink2(vec2(10.0, 6.0));
    let points: Vec<_> = samples
        .iter()
        .map(|(time, speed)| {
            pos2(
                inner.left() + (time - first.0) / span * inner.width(),
                inner.bottom() - speed / top * inner.height(),
            )
        })
        .collect();
    painter.line(points, Stroke::new(2.0, scheme.primary));
    painter.text(
        rect.right_top() + vec2(-10.0, 5.0),
        Align2::RIGHT_TOP,
        label,
        FontId::proportional(11.0),
        scheme.on_surface_variant,
    );
}

/// The progress of Material 3 Expressive: what is done is a wave, and what is
/// left is a line. The wave moves only while something happens.
pub(crate) fn wavy_progress(ui: &mut Ui, fraction: f32, running: bool, color: Color32) {
    const WAVE: f32 = 32.0;
    const THICK: f32 = 4.0;
    let (rect, response) = ui.allocate_exact_size(vec2(ui.available_width(), 16.0), Sense::hover());
    let how = motion::switched(ui.ctx(), response.id, running, Spring::SLOW_EFFECTS);
    let scheme = colors(ui);
    let painter = ui.painter_at(rect);
    let (left, right, y) = (rect.left() + 2.0, rect.right() - 2.0, rect.center().y);
    let end = egui::lerp(left..=right, fraction.clamp(0.0, 1.0));
    let phase = if running {
        ui.ctx().request_repaint_after(Duration::from_millis(33));
        (ui.input(|i| i.time) % 1.6) as f32 / 1.6 * TAU
    } else {
        0.0
    };
    if end + 8.0 < right {
        rod(
            &painter,
            pos2(end + 8.0, y),
            pos2(right, y),
            THICK,
            scheme.outline_variant,
        );
        painter.circle_filled(pos2(right, y), 2.0, color);
    }
    if end - left < 1.0 {
        return;
    }
    let steps = ((end - left) / 2.5).ceil().max(1.0) as usize;
    let points: Vec<Pos2> = (0..=steps)
        .map(|step| {
            let x = egui::lerp(left..=end, step as f32 / steps as f32);
            // Flat at both ends, so that it begins and ends on the line.
            let ends = ((x - left) / 12.0).min((end - x) / 12.0).clamp(0.0, 1.0);
            let wave = ((x - left) / WAVE * TAU - phase).sin();
            pos2(x, y + wave * 3.4 * ends * how)
        })
        .collect();
    painter.line(points, Stroke::new(THICK, color));
    for x in [left, end] {
        painter.circle_filled(pos2(x, y), THICK / 2.0, color);
    }
}

/// A line with round ends.
fn rod(painter: &Painter, from: Pos2, to: Pos2, thick: f32, color: Color32) {
    painter.line_segment([from, to], Stroke::new(thick, color));
    painter.circle_filled(from, thick / 2.0, color);
    painter.circle_filled(to, thick / 2.0, color);
}

/// Something is going on, and nobody knows for how long.
pub(crate) fn turning(ui: &mut Ui, size: f32) {
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    ui.ctx().request_repaint_after(Duration::from_millis(33));
    let turn = (ui.input(|i| i.time) % 4.0) as f32 / 4.0 * TAU;
    cookie_turned(ui.painter(), rect, colors(ui).primary, turn);
}

/// One of the shapes of Material 3 Expressive, with an icon inside.
pub(crate) fn cookie(ui: &mut Ui, size: f32, mark: &str, back: Color32, front: Color32) -> Rect {
    let (rect, _) = ui.allocate_exact_size(vec2(size, size), Sense::hover());
    cookie_at(ui.painter(), rect, back);
    ui.painter().text(
        rect.center(),
        Align2::CENTER_CENTER,
        mark,
        FontId::proportional(size * 0.44),
        front,
    );
    rect
}

pub(crate) fn cookie_at(painter: &Painter, rect: Rect, color: Color32) {
    cookie_turned(painter, rect, color, 0.0);
}

/// The scalloped shape, made of circles so that its edge is smooth.
pub(crate) fn cookie_turned(painter: &Painter, rect: Rect, color: Color32, turn: f32) {
    const BUMPS: usize = 9;
    let radius = rect.width() / 2.0;
    painter.circle_filled(rect.center(), radius * 0.86, color);
    for bump in 0..BUMPS {
        let angle = bump as f32 / BUMPS as f32 * TAU - TAU / 4.0 + turn;
        let center = rect.center() + Vec2::angled(angle) * radius * 0.7;
        painter.circle_filled(center, radius * 0.3, color);
    }
}

/// Buttons aligned to the right, in reading order.
pub(crate) fn footer<R>(ui: &mut Ui, content: impl FnOnce(&mut Ui) -> R) -> R {
    ui.add_space(8.0);
    // A plain right-to-left layout would take all the height that is left.
    let size = vec2(ui.available_width(), 34.0);
    ui.allocate_ui_with_layout(size, Layout::right_to_left(Align::Center), content)
        .inner
}

/// One-line label that shows the whole text when hovered.
pub(crate) fn truncated(ui: &mut Ui, text: impl Into<RichText>, full: &str) -> Response {
    ui.add(Label::new(text.into()).truncate())
        .on_hover_text(full)
}

pub(crate) fn mono(text: impl Into<String>) -> RichText {
    RichText::new(text).text_style(TextStyle::Monospace)
}

pub(crate) fn tinted(text: impl Into<String>, color: Color32) -> RichText {
    RichText::new(text).color(color)
}
