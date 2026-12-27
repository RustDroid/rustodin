//! The offline guides and their diagrams.

use eframe::egui::{
    Align2, Color32, CornerRadius, FontId, Grid, Label, OpenUrl, Pos2, Rect, RichText, Role,
    ScrollArea, Sense, Shape, Stroke, StrokeKind, TextEdit, Ui, WidgetInfo, pos2, text::LayoutJob,
    vec2,
};
use rustodin_core::Lang;
use rustodin_guides::{Block, Category, Diagram, Guide, NoteKind, Span, Target, find, search};

use crate::gui::Rustodin;
use crate::theme::{Tone, bold};
use crate::widgets::{empty, group, icon, is_dark, mono, notice};

#[derive(Debug, Default)]
pub(crate) struct GuidePanel {
    /// Guides opened one from another, for the Back button.
    path: Vec<String>,
    query: String,
    /// Result of the last search, and what was searched.
    found: Option<(Lang, String, Vec<&'static Guide>)>,
    wants_focus: bool,
}

impl GuidePanel {
    pub(crate) fn open(&mut self, slug: &str) {
        if self.path.last().is_none_or(|last| last != slug) {
            self.path.push(slug.to_owned());
        }
    }

    pub(crate) fn focus_search(&mut self) {
        self.path.clear();
        self.wants_focus = true;
    }
}

impl Rustodin {
    pub(crate) fn guide_page(&mut self, ui: &mut Ui) {
        let current = self
            .guide
            .path
            .last()
            .and_then(|slug| find(self.lang, slug));
        match current {
            Some(guide) => self.read_guide(ui, guide),
            None => self.guide_list(ui),
        }
    }

    fn guide_list(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        let hint = format!("{} {}", icon::SEARCH, lang.t("gui.guide.search"));
        let field = TextEdit::singleline(&mut self.guide.query)
            .hint_text(hint)
            .desired_width(f32::INFINITY);
        let response = ui.add(field).accessible_name(lang.t("gui.guide.search"));
        if std::mem::take(&mut self.guide.wants_focus) {
            response.request_focus();
        }
        ui.add_space(4.0);
        let current =
            |(of, query, _): &(Lang, String, Vec<_>)| *of == lang && *query == self.guide.query;
        if !self.guide.found.as_ref().is_some_and(current) {
            let query = self.guide.query.clone();
            let guides = search(lang, &query);
            self.guide.found = Some((lang, query, guides));
        }
        let found = self
            .guide
            .found
            .as_ref()
            .map_or(&[][..], |(_, _, guides)| guides.as_slice());
        let mut opened = None;
        ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            if found.is_empty() {
                empty(ui, lang.t("gui.guide.nothing"));
            }
            for category in Category::ALL {
                let guides: Vec<&&Guide> =
                    found.iter().filter(|g| g.category == category).collect();
                if guides.is_empty() {
                    continue;
                }
                group(ui, lang.t(category.key()), |ui| {
                    for guide in guides {
                        let title = RichText::new(&guide.title).size(14.0);
                        if ui.link(title).on_hover_text(&guide.summary).clicked() {
                            opened = Some(guide.slug);
                        }
                        ui.add(
                            Label::new(RichText::new(&guide.summary).weak().size(12.0)).truncate(),
                        );
                        ui.add_space(2.0);
                    }
                });
                ui.add_space(6.0);
            }
        });
        if let Some(slug) = opened {
            self.guide.open(slug);
        }
    }

    fn read_guide(&mut self, ui: &mut Ui, guide: &'static Guide) {
        let lang = self.lang;
        ui.horizontal(|ui| {
            if ui
                .button(format!("◀ {}", lang.t("gui.guide.back")))
                .clicked()
            {
                self.guide.path.pop();
            }
            if ui.button(lang.t("gui.guide.all")).clicked() {
                self.guide.path.clear();
            }
            ui.weak(lang.t(guide.category.key()));
        });
        ui.add_space(4.0);
        let mut target = None;
        ScrollArea::vertical()
            .id_salt(guide.slug)
            .auto_shrink(false)
            .show(ui, |ui| {
                // Long lines are hard to read.
                ui.set_max_width(ui.available_width().min(720.0));
                ui.heading(&guide.title);
                for block in &guide.blocks {
                    ui.add_space(5.0);
                    show_block(ui, block, &mut target);
                }
                ui.add_space(16.0);
            });
        match target {
            Some(Target::Guide(slug)) => self.guide.open(&slug),
            // Only the sites named in the guides, and only on a click.
            Some(Target::Web(url)) => ui.ctx().open_url(OpenUrl::new_tab(url)),
            None => {}
        }
    }
}

fn show_block(ui: &mut Ui, block: &Block, target: &mut Option<Target>) {
    match block {
        Block::Heading(_, text) => {
            ui.add_space(4.0);
            ui.label(bold(text).size(15.0));
        }
        Block::Paragraph(spans) => show_spans(ui, spans, target),
        Block::Bullets(items) => {
            for item in items {
                list_item(ui, "•", item, target);
            }
        }
        Block::Steps(items) => {
            for (index, item) in items.iter().enumerate() {
                list_item(ui, &format!("{}.", index + 1), item, target);
            }
        }
        Block::Note(kind, spans) => {
            let (tone, mark) = match kind {
                NoteKind::Note => (Tone::Blue, icon::INFO),
                NoteKind::Tip => (Tone::Green, icon::TIP),
                NoteKind::Warning => (Tone::Amber, icon::WARNING),
                NoteKind::Caution => (Tone::Red, icon::STOP_SIGN),
            };
            notice(ui, tone, mark, |ui| show_spans(ui, spans, target));
        }
        Block::Table(rows) => {
            let columns = rows.first().map_or(1, Vec::len).max(1);
            let width = (ui.available_width() / columns as f32 - 14.0).max(80.0);
            group(ui, "", |ui| {
                Grid::new(("table", rows.len(), block.text().len()))
                    .striped(true)
                    .max_col_width(width)
                    .spacing([12.0, 6.0])
                    .show(ui, |ui| {
                        for (index, row) in rows.iter().enumerate() {
                            for cell in row {
                                if index == 0 {
                                    let text: String = cell.iter().map(Span::text).collect();
                                    ui.add(Label::new(bold(text)).wrap());
                                } else {
                                    show_spans(ui, cell, target);
                                }
                            }
                            ui.end_row();
                        }
                    });
            });
        }
        Block::Code(text) => {
            group(ui, "", |ui| ui.label(mono(text)));
        }
        Block::Diagram(diagram) => show_diagram(ui, diagram),
    }
}

fn list_item(ui: &mut Ui, mark: &str, spans: &[Span], target: &mut Option<Target>) {
    ui.horizontal_top(|ui| {
        ui.add_space(8.0);
        // The text is a wrapped row, which is as tall as a control.
        let height = ui.spacing().interact_size.y;
        ui.add_sized([18.0, height], Label::new(mark));
        ui.vertical(|ui| show_spans(ui, spans, target));
    });
}

fn show_spans(ui: &mut Ui, spans: &[Span], target: &mut Option<Target>) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        for span in spans {
            match span {
                Span::Text(text) => {
                    let (circle, rest) = verdict_circle(text);
                    if let Some(tone) = circle {
                        ui.label(RichText::new(icon::DOT).color(tone.ink(is_dark(ui))));
                    }
                    ui.label(rest);
                }
                Span::Strong(text) => {
                    ui.label(bold(text));
                }
                Span::Code(text) => {
                    ui.label(RichText::new(text).code());
                }
                Span::Link(text, to) => {
                    if ui.link(text).clicked() {
                        *target = Some(to.clone());
                    }
                }
            }
        }
    });
}

/// The guides use colored circles that the embedded fonts do not have.
fn verdict_circle(text: &str) -> (Option<Tone>, &str) {
    for (circle, tone) in [
        ("🟢", Tone::Green),
        ("🟡", Tone::Amber),
        ("🔴", Tone::Red),
        ("⚪", Tone::Grey),
    ] {
        if let Some(rest) = text.strip_prefix(circle) {
            return (Some(tone), rest);
        }
    }
    (None, text)
}

const NODE: f32 = 150.0;
const GAP: f32 = 34.0;

/// Draws a flowchart. Nodes of the same rank share a row, or a column when the
/// diagram is horizontal and fits.
fn show_diagram(ui: &mut Ui, diagram: &Diagram) {
    let ranks = diagram.ranks();
    let depth = ranks.iter().max().map_or(0, |r| r + 1);
    let room = ui.available_width() - 8.0;
    let horizontal = diagram.horizontal && depth as f32 * (NODE * 0.7 + GAP) <= room;
    let breadth = (0..depth)
        .map(|r| ranks.iter().filter(|x| **x == r).count())
        .max()
        .unwrap_or(1);
    let node_width = if horizontal {
        ((room - GAP * (depth - 1) as f32) / depth as f32).min(NODE)
    } else {
        ((room - 14.0 * (breadth - 1) as f32) / breadth as f32).min(NODE * 1.6)
    };

    let font = FontId::proportional(12.5);
    let ink = ui.visuals().text_color();
    let galleys: Vec<_> = diagram
        .nodes
        .iter()
        .map(|text| {
            let mut job = LayoutJob::simple(text.clone(), font.clone(), ink, node_width - 14.0);
            job.halign = eframe::egui::Align::Center;
            ui.painter().layout_job(job)
        })
        .collect();
    let node_height = galleys.iter().map(|g| g.size().y).fold(0.0, f32::max) + 14.0;
    let size = if horizontal {
        vec2(room, breadth as f32 * (node_height + 12.0))
    } else {
        vec2(room, depth as f32 * (node_height + GAP) - GAP + 4.0)
    };
    let (area, response) = ui.allocate_exact_size(size, Sense::hover());
    let description = diagram.nodes.join(" → ");
    response.widget_info(|| WidgetInfo::labeled(Role::Label, true, &description));

    let mut placed = vec![0usize; depth];
    let rects: Vec<Rect> = ranks
        .iter()
        .map(|rank| {
            let index = placed[*rank] as f32;
            placed[*rank] += 1;
            let siblings = ranks.iter().filter(|r| *r == rank).count() as f32;
            let min = if horizontal {
                let top = area.center().y - (siblings * (node_height + 12.0) - 12.0) / 2.0;
                pos2(
                    area.left() + *rank as f32 * (node_width + GAP),
                    top + index * (node_height + 12.0),
                )
            } else {
                let left = area.center().x - (siblings * (node_width + 14.0) - 14.0) / 2.0;
                pos2(
                    left + index * (node_width + 14.0),
                    area.top() + *rank as f32 * (node_height + GAP),
                )
            };
            Rect::from_min_size(min, vec2(node_width, node_height))
        })
        .collect();

    let dark = is_dark(ui);
    let painter = ui.painter_at(area.expand(2.0));
    let line = Stroke::new(1.5, Tone::Grey.ink(dark));
    for edge in &diagram.edges {
        let (from, to) = (rects[edge.from], rects[edge.to]);
        let (start, end) = if horizontal {
            (from.right_center(), to.left_center())
        } else {
            (from.center_bottom(), to.center_top())
        };
        arrow(&painter, start, end, line);
        if let Some(label) = &edge.label {
            let middle = start.lerp(end, 0.45);
            let galley = painter.layout_no_wrap(label.clone(), FontId::proportional(11.0), ink);
            let back = Align2::CENTER_CENTER.anchor_size(middle, galley.size() + vec2(8.0, 2.0));
            painter.rect_filled(back, CornerRadius::same(3), ui.visuals().panel_fill);
            painter.galley(back.min + vec2(4.0, 1.0), galley, ink);
        }
    }
    for (rect, galley) in rects.iter().zip(galleys) {
        painter.rect(
            *rect,
            CornerRadius::same(5),
            Tone::Blue.fill(dark),
            Stroke::new(1.0, Tone::Blue.ink(dark)),
            StrokeKind::Inside,
        );
        // Centered text is positioned by its middle.
        let at = pos2(rect.center().x, rect.center().y - galley.size().y / 2.0);
        painter.galley(at, galley, Color32::PLACEHOLDER);
    }
}

fn arrow(painter: &eframe::egui::Painter, start: Pos2, end: Pos2, stroke: Stroke) {
    painter.line_segment([start, end], stroke);
    let direction = (end - start).normalized();
    let side = vec2(-direction.y, direction.x) * 4.0;
    let base = end - direction * 7.0;
    painter.add(Shape::convex_polygon(
        vec![end, base + side, base - side],
        stroke.color,
        Stroke::NONE,
    ));
}
