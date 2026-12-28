//! The welcome and the short tutorial, shown the first time.

use eframe::egui::{
    Align, Align2, CentralPanel, FontId, Frame, Grid, Id, Layout, Margin, Rect, ScrollArea, Sense,
    Ui, lerp, pos2, vec2,
};

use super::settings::language_and_colors;
use crate::gui::{Page, Rustodin};
use crate::motion::{self, Spring};
use crate::theme::{PILL, Scheme, bold, colors};
use crate::widgets::{Look, button, card, cookie, cookie_turned, icon, sized_button};

/// One screen of the tutorial.
struct Step {
    mark: &'static str,
    key: &'static str,
    /// Icon, title and text.
    lines: [(&'static str, &'static str, &'static str); 3],
}

const STEPS: [Step; 5] = [
    Step {
        mark: icon::FLASH,
        key: "gui.tour.flash",
        lines: [
            (
                icon::FOLDER,
                "gui.tour.flash_open",
                "gui.tour.flash_open_text",
            ),
            (
                icon::ANALYZE,
                "gui.tour.flash_analyze",
                "gui.tour.flash_analyze_text",
            ),
            (
                icon::START,
                "gui.tour.flash_start",
                "gui.tour.flash_start_text",
            ),
        ],
    },
    Step {
        mark: icon::SIDELOAD,
        key: "gui.tour.sideload",
        lines: [
            (
                icon::FOLDER,
                "gui.tour.sideload_choose",
                "gui.tour.sideload_choose_text",
            ),
            (
                icon::RESTART,
                "gui.tour.sideload_auto",
                "gui.tour.sideload_auto_text",
            ),
            (
                icon::LOG,
                "gui.tour.sideload_logs",
                "gui.tour.sideload_logs_text",
            ),
        ],
    },
    Step {
        mark: icon::PHONE,
        key: "gui.tour.device",
        lines: [
            (
                icon::GEAR,
                "gui.tour.device_debugging",
                "gui.tour.device_debugging_text",
            ),
            (
                icon::PLUG,
                "gui.tour.device_cable",
                "gui.tour.device_cable_text",
            ),
            (
                icon::RESTART,
                "gui.tour.device_modes",
                "gui.tour.device_modes_text",
            ),
        ],
    },
    Step {
        mark: icon::SHIELD,
        key: "gui.tour.safety",
        lines: [
            (
                icon::SAVE,
                "gui.tour.safety_backup",
                "gui.tour.safety_backup_text",
            ),
            (
                icon::PHONE,
                "gui.tour.safety_model",
                "gui.tour.safety_model_text",
            ),
            (
                icon::PLUG,
                "gui.tour.safety_cable",
                "gui.tour.safety_cable_text",
            ),
        ],
    },
    Step {
        mark: icon::HELP,
        key: "gui.tour.help",
        lines: [
            (
                icon::BOOK,
                "gui.tour.help_guides",
                "gui.tour.help_guides_text",
            ),
            (icon::LOG, "gui.tour.help_log", "gui.tour.help_log_text"),
            (
                icon::SIMULATE,
                "gui.tour.help_simulator",
                "gui.tour.help_simulator_text",
            ),
        ],
    },
];
/// The welcome and the steps.
const COUNT: usize = STEPS.len() + 1;

impl Rustodin {
    pub(crate) fn welcome(&mut self, ui: &mut Ui) {
        let scheme = colors(ui);
        let at = self.tour.unwrap_or(0).min(COUNT - 1);
        let ctx = ui.ctx().clone();
        let time = self.tour_time;
        self.tour_steps.begin(&ctx, at, vec2(1.0, 0.0));
        let frame = Frame::new()
            .fill(scheme.page())
            .inner_margin(Margin::same(24));
        CentralPanel::default().frame(frame).show(ui, |ui| {
            decorate(ui, scheme, at, time);
            let whole = ui.available_rect_before_wrap();
            let size = vec2(whole.width().min(760.0), whole.height().min(620.0));
            let place = Rect::from_center_size(whole.center(), size);
            let layout = Layout::top_down(Align::Min);
            let inside = eframe::egui::UiBuilder::new()
                .max_rect(place)
                .layout(layout);
            let from = motion::mark(ui);
            ui.scope_builder(inside, |ui| {
                card(ui, scheme.card(), |ui| {
                    let footer = 60.0;
                    let room = place.height() - footer - 32.0;
                    let (step, area) = (motion::mark(ui), ui.available_rect_before_wrap());
                    ui.allocate_ui(vec2(ui.available_width(), room), |ui| {
                        ui.set_min_height(room);
                        ScrollArea::vertical()
                            .id_salt(("tour", at))
                            .auto_shrink(false)
                            .show(ui, |ui| match at.checked_sub(1) {
                                None => self.hello(ui),
                                Some(step) => self.tour_step(ui, &STEPS[step]),
                            });
                    });
                    // Up to the edges of the card.
                    let area = Rect::from_min_size(area.min, vec2(area.width(), room));
                    let area = area.expand2(vec2(14.0, 0.0));
                    self.tour_steps.drew(ui, 0, at, area, step);
                    self.tour_steps.finish(ui, scheme.card());
                    let size = vec2(ui.available_width(), 46.0);
                    let layout = Layout::right_to_left(Align::Center);
                    ui.allocate_ui_with_layout(size, layout, |ui| self.tour_buttons(ui, at));
                });
            });
            let how = motion::since(&ctx, time, 0.05, Spring::SPATIAL);
            let below = vec2(0.0, 90.0 * (1.0 - how));
            motion::shift_since(ui, from, below, (how * 2.0).clamp(0.0, 1.0));
        });
        motion::advance(&ctx, &mut self.tour_time);
    }

    fn hello(&mut self, ui: &mut Ui) {
        let lang = self.lang;
        let scheme = colors(ui);
        ui.vertical_centered(|ui| {
            ui.add_space(14.0);
            let (rect, _) = ui.allocate_exact_size(vec2(124.0, 124.0), Sense::hover());
            // It rolls into its place.
            let how = motion::since(ui.ctx(), self.tour_time, 0.1, Spring::SLOW);
            let rect = Rect::from_center_size(rect.center(), rect.size() * how);
            let color = scheme.primary_container;
            cookie_turned(ui.painter(), rect, color, -2.4 * (1.0 - how));
            if let Some(logo) = &self.logo {
                let whole = Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0));
                let white = eframe::egui::Color32::WHITE;
                ui.painter()
                    .image(logo.id(), rect.shrink(27.0 * how), whole, white);
            }
            ui.add_space(8.0);
            motion::group(ui, Some(0.12), |ui| {
                ui.label(bold(lang.t("gui.tour.welcome")).size(30.0));
            });
            motion::group(ui, Some(0.17), |ui| {
                ui.label(lang.t("gui.tour.welcome_about"));
            });
            ui.add_space(14.0);
        });
        let mut settings = self.settings.clone();
        let margin = ((ui.available_width() - 370.0) / 2.0).max(0.0);
        motion::group(ui, Some(0.23), |ui| {
            ui.horizontal(|ui| {
                ui.add_space(margin);
                ui.vertical(|ui| {
                    Grid::new("welcome")
                        .num_columns(2)
                        .spacing([14.0, 8.0])
                        .show(ui, |ui| language_and_colors(ui, lang, &mut settings));
                });
            });
        });
        if settings != self.settings {
            let ctx = ui.ctx().clone();
            self.change_settings(&ctx, |s| *s = settings);
        }
        ui.add_space(12.0);
        motion::group(ui, Some(0.29), |ui| {
            ui.vertical_centered(|ui| ui.weak(lang.t("gui.tour.later")));
        });
    }

    fn tour_step(&mut self, ui: &mut Ui, step: &Step) {
        let lang = self.lang;
        let scheme = colors(ui);
        ui.vertical_centered(|ui| {
            ui.add_space(10.0);
            let (back, front) = (scheme.primary_container, scheme.on_primary_container);
            motion::group(ui, Some(0.0), |ui| cookie(ui, 96.0, step.mark, back, front));
            ui.add_space(6.0);
            motion::group(ui, Some(0.03), |ui| {
                ui.label(bold(lang.t(step.key)).size(26.0));
            });
            ui.add_space(12.0);
        });
        for (index, (mark, title, text)) in step.lines.into_iter().enumerate() {
            let delay = 0.06 + 0.04 * index as f32;
            motion::group(ui, Some(delay), |ui| {
                card(ui, scheme.container_low, |ui| {
                    ui.horizontal(|ui| {
                        let back = scheme.secondary_container;
                        cookie(ui, 38.0, mark, back, scheme.on_secondary_container);
                        ui.add_space(4.0);
                        ui.vertical(|ui| {
                            ui.label(bold(lang.t(title)).size(14.5));
                            ui.label(lang.t(text));
                        });
                    });
                });
            });
            ui.add_space(8.0);
        }
    }

    /// From right to left.
    fn tour_buttons(&mut self, ui: &mut Ui, at: usize) {
        let lang = self.lang;
        let last = at + 1 == COUNT;
        let (mark, key) = if last {
            (icon::CHECK, "gui.tour.done")
        } else {
            (icon::NEXT, "gui.tour.next")
        };
        let size = vec2(140.0, 44.0);
        if sized_button(ui, size, true, Look::Filled, mark, lang.t(key)).clicked() {
            if last {
                self.end_tour(ui);
            } else {
                self.tour = Some(at + 1);
            }
        }
        if at > 0 && button(ui, Look::Tonal, icon::BACK, lang.t("gui.guide.back")).clicked() {
            self.tour = Some(at - 1);
        }
        if !last && button(ui, Look::Text, "", lang.t("gui.tour.skip")).clicked() {
            self.end_tour(ui);
        }
        let size = vec2(ui.available_width(), 44.0);
        ui.allocate_ui_with_layout(size, Layout::left_to_right(Align::Center), |ui| {
            dots(ui, colors(ui), at);
        });
    }

    fn end_tour(&mut self, ui: &Ui) {
        self.tour = None;
        self.page = Page::Flash;
        if !self.settings.welcomed {
            let ctx = ui.ctx().clone();
            self.change_settings(&ctx, |s| s.welcomed = true);
        }
        self.offer_menu_once();
    }
}

/// Where in the tutorial this is: the current dot is a pill.
fn dots(ui: &mut Ui, scheme: &Scheme, at: usize) {
    let (rect, response) = ui.allocate_exact_size(vec2(130.0, 12.0), Sense::hover());
    let text = format!("{}/{COUNT}", at + 1);
    response
        .widget_info(|| eframe::egui::WidgetInfo::labeled(eframe::egui::Role::Label, true, &text));
    let mut x = rect.left();
    for step in 0..COUNT {
        let id = response.id.with(step);
        let how = motion::switched(ui.ctx(), id, step == at, Spring::SPATIAL);
        let width = lerp(9.0..=28.0, how);
        let dot = Rect::from_min_size(pos2(x, rect.center().y - 4.5), vec2(width, 9.0));
        let color = scheme
            .outline_variant
            .lerp_to_gamma(scheme.primary, how.clamp(0.0, 1.0));
        ui.painter().rect_filled(dot, PILL, color);
        x += width + 6.0;
    }
}

/// Large shapes behind the card. They come in one after the other, and move to
/// another place with each step.
fn decorate(ui: &Ui, scheme: &Scheme, at: usize, time: f32) {
    let area = ui.max_rect().expand(24.0);
    let painter = ui.painter_at(area);
    let step = motion::follow(ui.ctx(), Id::unique("decoration"), at as f32, Spring::SLOW);
    let shapes = [
        (
            area.left_top() + vec2(30.0, 60.0),
            260.0,
            scheme.primary_container,
        ),
        (
            area.right_bottom() - vec2(20.0, 40.0),
            340.0,
            scheme.tertiary_container,
        ),
        (
            area.right_top() + vec2(-90.0, 40.0),
            120.0,
            scheme.secondary_container,
        ),
    ];
    let mut mark = (area.center(), 0.0);
    for (index, (home, size, color)) in shapes.into_iter().enumerate() {
        let how = motion::since(ui.ctx(), time, 0.08 * index as f32, Spring::SLOW);
        // Around the place of the first step, each one in its own way.
        let side = if index == 1 { -1.0 } else { 1.0 };
        let angle = side * step * 0.9;
        let center = home + (vec2(angle.cos(), angle.sin()) - vec2(1.0, 0.0)) * 70.0;
        let rect = Rect::from_center_size(center, vec2(size, size) * how);
        cookie_turned(
            &painter,
            rect,
            color,
            side * (step * 0.7 - 2.0 * (1.0 - how)),
        );
        if index == 1 {
            mark = (center - vec2(90.0, 90.0), how);
        }
    }
    let (place, how) = mark;
    let from = motion::mark(ui);
    painter.text(
        place,
        Align2::CENTER_CENTER,
        icon::FLASH,
        FontId::proportional(70.0),
        scheme.on_tertiary_container.gamma_multiply(0.25),
    );
    motion::zoom_since(ui, from, place, how);
}
