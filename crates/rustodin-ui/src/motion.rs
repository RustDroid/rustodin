//! Movement in the way of Android: springs instead of fixed times, pages that
//! slide in, and the motion blur of a camera.
//!
//! What moves is always a picture of what was just drawn. The controls are
//! already in their final place and work, so nobody waits for an animation.
//!
//! The springs are the ones of Material 3 Expressive, with the numbers of
//! `ExpressiveMotionTokens` in androidx.compose.material3.

use std::f32::consts::FRAC_PI_2;
use std::hash::{DefaultHasher, Hash, Hasher};
use std::ops::Range;

use eframe::egui::emath::TSTransform;
use eframe::egui::epaint::ClippedShape;
use eframe::egui::epaint::shape_transform::adjust_colors;
use eframe::egui::layers::{PaintList, ShapeIdx};
use eframe::egui::{
    Color32, Context, Id, LayerId, Mesh, Order, Pos2, Rect, Shape, Ui, Vec2, lerp, pos2, vec2,
};

/// Something with a mass of one that is pulled to its place.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Spring {
    /// Below one it goes a little too far and comes back.
    damping: f32,
    stiffness: f32,
}

impl Spring {
    /// For what moves across a part of the window.
    pub(crate) const SPATIAL: Self = Self::new(0.8, 380.0);
    /// For small things, such as a switch.
    pub(crate) const FAST: Self = Self::new(0.6, 800.0);
    /// For what moves across the whole window.
    pub(crate) const SLOW: Self = Self::new(0.8, 200.0);
    /// For colors, which cannot go too far.
    pub(crate) const EFFECTS: Self = Self::new(1.0, 1600.0);
    /// The same, for what should be noticed.
    pub(crate) const SLOW_EFFECTS: Self = Self::new(1.0, 200.0);

    const fn new(damping: f32, stiffness: f32) -> Self {
        Self { damping, stiffness }
    }

    /// The distance that is left and the speed, some seconds later. The result
    /// does not depend on how many steps were made.
    fn step(self, distance: f32, speed: f32, time: f32) -> (f32, f32) {
        let natural = self.stiffness.sqrt();
        let decay = self.damping * natural;
        let fade = (-decay * time).exp();
        if self.damping >= 1.0 {
            let pull = speed + natural * distance;
            return (
                (distance + pull * time) * fade,
                (speed - natural * pull * time) * fade,
            );
        }
        let turn = natural * (1.0 - self.damping * self.damping).sqrt();
        let (sin, cos) = (turn * time).sin_cos();
        let side = (speed + decay * distance) / turn;
        (
            (distance * cos + side * sin) * fade,
            (speed * cos - (distance * turn + decay * side) * sin) * fade,
        )
    }

    /// From 0 to about 1, some seconds after the start.
    pub(crate) fn at(self, time: f32) -> f32 {
        if time > 0.0 {
            1.0 + self.step(-1.0, 0.0, time).0
        } else {
            0.0
        }
    }
}

/// What the user chose in the settings.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
struct Choice {
    animations: bool,
    blur: bool,
}

pub(crate) fn select(ctx: &Context, animations: bool, blur: bool) {
    let choice = Choice { animations, blur };
    ctx.data_mut(|d| d.insert_temp(Id::unique("motion"), choice));
}

fn choice(ctx: &Context) -> Choice {
    ctx.data(|d| d.get_temp(Id::unique("motion")))
        .unwrap_or_default()
}

/// Seconds since the last frame. After a stall, such as the first time that a
/// page is laid out, things go on from where they were instead of jumping.
fn passed(ctx: &Context) -> f32 {
    if ctx.current_pass_index() > 0 {
        return 0.0;
    }
    ctx.input(|i| i.stable_dt.min(i.predicted_dt.max(1.0 / 30.0)))
}

/// From 0 to 1, between two moments.
fn ramp(time: f32, from: f32, length: f32) -> f32 {
    ((time - from) / length).clamp(0.0, 1.0)
}

/// A value on its way to `target`, which may change at any time.
pub(crate) fn follow(ctx: &Context, id: Id, target: f32, spring: Spring) -> f32 {
    let id = id.with("spring");
    let before = ctx.data(|d| d.get_temp::<(f32, f32)>(id));
    let (mut value, mut speed) = before.unwrap_or((target, 0.0));
    if !choice(ctx).animations {
        (value, speed) = (target, 0.0);
    } else if value != target || speed != 0.0 {
        let (left, now) = spring.step(value - target, speed, passed(ctx));
        if left.abs() < 0.001 && now.abs() < 0.02 {
            (value, speed) = (target, 0.0);
        } else {
            (value, speed) = (target + left, now);
            ctx.request_repaint();
        }
    }
    if before != Some((value, speed)) {
        ctx.data_mut(|d| d.insert_temp(id, (value, speed)));
    }
    value
}

/// The same for something that is on or off.
pub(crate) fn switched(ctx: &Context, id: Id, on: bool, spring: Spring) -> f32 {
    follow(ctx, id, f32::from(u8::from(on)), spring)
}

/// A size that jumps a little whenever `what` changes, and is 1 otherwise.
pub(crate) fn pop(ctx: &Context, id: Id, what: impl Hash) -> f32 {
    /// About 8% larger at the most.
    const KICK: f32 = 4.5;
    let id = id.with("pop");
    let mut hasher = DefaultHasher::new();
    what.hash(&mut hasher);
    let what = hasher.finish();
    let before = ctx.data(|d| d.get_temp::<(u64, f32, f32)>(id));
    let (last, mut value, mut speed) = before.unwrap_or((what, 0.0, 0.0));
    if !choice(ctx).animations {
        (value, speed) = (0.0, 0.0);
    } else {
        if last != what {
            speed = KICK;
        }
        if value != 0.0 || speed != 0.0 {
            (value, speed) = Spring::FAST.step(value, speed, passed(ctx));
            if value.abs() < 0.001 && speed.abs() < 0.02 {
                (value, speed) = (0.0, 0.0);
            } else {
                ctx.request_repaint();
            }
        }
    }
    if before != Some((what, value, speed)) {
        ctx.data_mut(|d| d.insert_temp(id, (what, value, speed)));
    }
    1.0 + value
}

/// The place in the list of what is drawn next.
pub(crate) fn mark(ui: &Ui) -> usize {
    let layer = ui.layer_id();
    ui.ctx()
        .graphics(|g| g.get(layer).map_or(0, |list| list.next_idx().0))
}

fn edit_since(ui: &Ui, from: usize, change: impl Fn(&mut ClippedShape)) {
    let layer = ui.layer_id();
    ui.ctx().graphics_mut(|g| {
        let list = g.entry(layer);
        for index in from..list.next_idx().0 {
            list.mutate_shape(ShapeIdx(index), &change);
        }
    });
}

/// Moves and fades what was drawn since `from`.
pub(crate) fn shift_since(ui: &Ui, from: usize, by: Vec2, alpha: f32) {
    if by == Vec2::ZERO && alpha >= 1.0 {
        return;
    }
    edit_since(ui, from, |shape| {
        shape.clip_rect = shape.clip_rect.translate(by);
        place(shape, TSTransform::from_translation(by));
        fade(&mut shape.shape, alpha);
    });
}

/// Draws what came since `from` larger or smaller, without moving its center.
pub(crate) fn zoom_since(ui: &Ui, from: usize, center: Pos2, scale: f32) {
    if scale != 1.0 {
        let how = around(center, scale);
        edit_since(ui, from, |shape| place(shape, how));
    }
}

fn around(center: Pos2, scale: f32) -> TSTransform {
    TSTransform::new(center.to_vec2() * (1.0 - scale), scale)
}

/// After the letters were put on the pixels of the screen, so that they do not
/// tremble on the way.
fn place(shape: &mut ClippedShape, how: TSTransform) {
    shape.transform_after_tessellation = how * shape.transform_after_tessellation;
}

fn fade(shape: &mut Shape, alpha: f32) {
    if alpha >= 1.0 {
        return;
    }
    match shape {
        // Several texts share their letters, so those are not touched.
        Shape::Text(text) => text.opacity_factor *= alpha,
        Shape::Vec(shapes) => shapes.iter_mut().for_each(|s| fade(s, alpha)),
        other => adjust_colors(other, move |color| *color = color.gamma_multiply(alpha)),
    }
}

/// Something that arrives in one piece.
#[derive(Clone)]
struct Group {
    layer: LayerId,
    shapes: Range<usize>,
    top: f32,
    /// Seconds. By default, what is closer to where it comes from is first.
    delay: Option<f32>,
}

fn with_groups<R>(ctx: &Context, change: impl FnOnce(&mut Vec<Group>) -> R) -> R {
    ctx.data_mut(|d| change(d.get_temp_mut_or_default(Id::unique("groups"))))
}

/// Adds the time of this frame to a clock that somebody started at zero.
pub(crate) fn advance(ctx: &Context, clock: &mut f32) {
    *clock += passed(ctx);
}

/// How far something is that starts when a clock shows `start`. It is all the
/// way there without animations. Keeps drawing until the end.
pub(crate) fn since(ctx: &Context, clock: f32, start: f32, spring: Spring) -> f32 {
    let time = clock - start;
    if time > 2.0 * LENGTH || !choice(ctx).animations {
        return 1.0;
    }
    ctx.request_repaint();
    spring.at(time)
}

/// Before anything of the window is drawn.
pub(crate) fn begin_frame(ctx: &Context) {
    with_groups(ctx, Vec::clear);
}

/// Draws something that moves as one piece when its page arrives.
pub(crate) fn group<R>(ui: &mut Ui, delay: Option<f32>, content: impl FnOnce(&mut Ui) -> R) -> R {
    if !choice(ui.ctx()).animations {
        return content(ui);
    }
    let (from, top) = (mark(ui), ui.cursor().top());
    let result = content(ui);
    let group = Group {
        layer: ui.layer_id(),
        shapes: from..mark(ui),
        top,
        delay,
    };
    with_groups(ui.ctx(), |all| {
        // The ones inside of it go along.
        all.retain(|g| g.layer != group.layer || g.shapes.start < from);
        all.push(group);
    });
    result
}

/// A part of the window in this frame.
struct Drawn {
    part: usize,
    content: usize,
    area: Rect,
    shapes: Range<usize>,
    groups: Vec<Group>,
}

impl Drawn {
    fn copy(list: &PaintList, shapes: Range<usize>) -> Vec<ClippedShape> {
        list.all_entries()
            .skip(shapes.start)
            .take(shapes.len())
            .filter(|s| !matches!(s.shape, Shape::Noop))
            .cloned()
            .collect()
    }

    fn picture(&self, runs: Vec<Run>) -> Picture {
        Picture {
            part: self.part,
            content: self.content,
            area: self.area,
            runs,
        }
    }

    /// As it is, for the day it leaves.
    fn whole(&self, list: &PaintList) -> Picture {
        let shapes = Self::copy(list, self.shapes.clone());
        self.picture(vec![Run { delay: 0.0, shapes }])
    }

    /// In the pieces that arrive one after the other.
    fn pieces(&self, list: &PaintList, way: Vec2) -> Picture {
        /// Between the first piece and the last one.
        const SPREAD: f32 = 0.07;
        let mut runs = Vec::new();
        let mut run = |shapes: Range<usize>, delay| {
            if !shapes.is_empty() {
                let shapes = Self::copy(list, shapes);
                runs.push(Run { delay, shapes });
            }
        };
        let mut next = self.shapes.start;
        for group in &self.groups {
            run(next..group.shapes.start, 0.0);
            let down = (group.top - self.area.top()) / self.area.height().max(1.0);
            let order = if way.y < 0.0 { 1.0 - down } else { down };
            let delay = group.delay.unwrap_or(SPREAD * order.clamp(0.0, 1.0));
            run(group.shapes.clone(), delay);
            next = group.shapes.end;
        }
        run(next..self.shapes.end, 0.0);
        self.picture(runs)
    }
}

#[derive(Clone)]
struct Run {
    delay: f32,
    shapes: Vec<ClippedShape>,
}

/// What a part of the window looked like.
#[derive(Clone)]
struct Picture {
    part: usize,
    content: usize,
    /// Nothing is drawn outside of it.
    area: Rect,
    runs: Vec<Run>,
}

impl Picture {
    fn is_of(&self, drawn: &Drawn) -> bool {
        self.part == drawn.part && self.content == drawn.content
    }

    fn len(&self) -> usize {
        self.runs.iter().map(|r| r.shapes.len()).sum()
    }

    /// How far it goes, in the direction of `way`.
    fn travel(&self, way: Vec2) -> f32 {
        let length = (self.area.size() * way.abs()).max_elem();
        (length * 0.45).clamp(16.0, 320.0)
    }

    /// Draws it the way a camera sees it, with the shutter open while it moved.
    /// `at` tells the place and the visibility of a piece some seconds ago.
    fn expose(
        &self,
        list: &mut PaintList,
        alpha: f32,
        blur: Option<Blur>,
        at: impl Fn(&Run, f32) -> (Vec2, f32),
    ) {
        for run in &self.runs {
            let (to, visible) = at(run, 0.0);
            let alpha = alpha * visible;
            if alpha <= 0.0 {
                continue;
            }
            let path = at(run, SHUTTER).0 - to;
            let samples = blur.map_or(1, |blur| {
                let limit = MOST_SAMPLES.min(MOST_SHAPES / self.len().max(1));
                let wanted = (path.length() / SAMPLE_DISTANCE).min(limit as f32 * blur.quality);
                wanted.ceil().max(1.0) as usize
            });
            for shape in &run.shapes {
                let smeared = blur
                    .filter(|_| samples > 1)
                    .and_then(|blur| smear(shape, to, path, alpha, blur.pixel));
                if let Some(mesh) = smeared {
                    list.add(self.area, Shape::mesh(mesh));
                    continue;
                }
                for sample in (0..samples).rev() {
                    let by = to + path * (sample as f32 / samples as f32);
                    self.draw(list, shape, by, share(alpha, samples));
                }
            }
        }
    }

    fn draw(&self, list: &mut PaintList, original: &ClippedShape, by: Vec2, alpha: f32) {
        let clip = original.clip_rect.translate(by).intersect(self.area);
        if !clip.is_positive() {
            return;
        }
        let mut copy = original.clone();
        fade(&mut copy.shape, alpha);
        place(&mut copy, TSTransform::from_translation(by));
        let after = copy.transform_after_tessellation;
        let index = list.add(clip, copy.shape);
        list.mutate_shape(index, |s| s.transform_after_tessellation = after);
    }
}

#[derive(Clone, Copy)]
struct Blur {
    /// Lower on computers that cannot draw this in time.
    quality: f32,
    /// The size of a pixel of the screen, in points.
    pixel: f32,
}

/// The opacity of each one of several copies, so that they are nearly `alpha`
/// where all of them meet. With only a fair part for each one, letters would
/// lose their contrast.
fn share(alpha: f32, samples: usize) -> f32 {
    if samples < 2 {
        return alpha;
    }
    1.0 - (1.0 - 0.94 * alpha).powf(1.0 / samples as f32)
}

/// The exact blur of a filled rectangle that was `path` away from `to`, along
/// one of the axes. `None` for everything else, which is drawn as copies.
fn smear(shape: &ClippedShape, to: Vec2, path: Vec2, alpha: f32, pixel: f32) -> Option<Mesh> {
    let Shape::Rect(filled) = &shape.shape else {
        return None;
    };
    let plain = filled.stroke.is_empty()
        && filled.brush.is_none()
        && filled.blur_width == 0.0
        && filled.angle == 0.0
        && shape.transform_after_tessellation == TSTransform::IDENTITY;
    let across = path.x.abs() > path.y.abs();
    let (path, aside) = if across {
        (path.x, path.y)
    } else {
        (path.y, path.x)
    };
    if !plain || aside.abs() > pixel {
        return None;
    }
    // From here on it moves along the second axis.
    let turn = |x: f32, y: f32| if across { pos2(y, x) } else { pos2(x, y) };
    let turned = |r: Rect| Rect::from_min_max(turn(r.min.x, r.min.y), turn(r.max.x, r.max.y));
    let to = turn(to.x, to.y);
    let (body, clip) = (turned(filled.rect), turned(shape.clip_rect));
    let snap = |x: f32| ((x + to.x) / pixel).round() * pixel;
    let (left, right) = (snap(body.left()), snap(body.right()));
    let first = left.max(clip.left() + to.x);
    let last = right.min(clip.right() + to.x);
    if last <= first || clip.bottom() <= clip.top() {
        return Some(Mesh::default());
    }
    let (near, far) = (to.y + path.min(0.0), to.y + path.max(pixel));
    let most = 0.5 * body.width().min(body.height());
    let radius = |r: u8| f32::from(r).min(most);
    let r = filled.corner_radius;
    let (ne, sw) = if across { (r.sw, r.ne) } else { (r.ne, r.sw) };
    let [nw, ne, sw, se] = [r.nw, ne, sw, r.se].map(radius);

    let mut columns = vec![left, right];
    for step in 1..=CORNER_STEPS {
        let turn = step as f32 / CORNER_STEPS as f32 * FRAC_PI_2;
        let part = 1.0 - turn.cos();
        columns.extend([left + nw * part, left + sw * part]);
        columns.extend([right - ne * part, right - se * part]);
    }
    columns.iter_mut().for_each(|x| *x = x.clamp(first, last));
    columns.sort_by(f32::total_cmp);
    columns.dedup();

    let inset = |radius: f32, distance: f32| {
        let left = (radius - distance).max(0.0);
        radius - (radius * radius - left * left).max(0.0).sqrt()
    };
    let mut mesh = Mesh::default();
    for (index, x) in columns.into_iter().enumerate() {
        let above = inset(nw, x - left).max(inset(ne, right - x));
        let below = inset(sw, x - left).max(inset(se, right - x));
        let top = (body.top() + above).clamp(clip.top(), clip.bottom());
        let bottom = (body.bottom() - below).min(clip.bottom()).max(top);
        let peak = ((bottom - top) / (far - near)).min(1.0);
        let full = filled.fill.gamma_multiply(alpha * peak);
        let (a, b) = (top + far, bottom + near);
        for (y, color) in [
            (top + near, Color32::TRANSPARENT),
            (a.min(b), full),
            (a.max(b), full),
            (bottom + far, Color32::TRANSPARENT),
        ] {
            mesh.colored_vertex(turn(x, y), color);
        }
        for row in (0..3).filter(|_| index > 0) {
            let here = (index * 4) as u32 + row;
            mesh.add_triangle(here - 4, here - 3, here);
            mesh.add_triangle(here - 3, here, here + 1);
        }
    }
    Some(mesh)
}

/// Lines that make a round corner.
const CORNER_STEPS: usize = 7;
/// Seconds that the shutter is open. Longer than in a film, so that the blur is
/// also seen on fast screens.
const SHUTTER: f32 = 1.0 / 40.0;
/// Points between two copies.
const SAMPLE_DISTANCE: f32 = 2.5;
const MOST_SAMPLES: usize = 18;
/// Shapes that one part may cost in one frame.
const MOST_SHAPES: usize = 14_000;

/// Seconds that a movement takes, after its delay.
const LENGTH: f32 = 0.6;

/// One content taking the place of another.
struct Change {
    time: f32,
    /// Where the new content comes from.
    way: Vec2,
    leaving: Vec<Picture>,
    /// Where the leaving content was, as a part of the way, and how visible.
    /// It may have been on its way in.
    held: (Vec2, f32),
    /// The parts that are new. Known after they are drawn.
    entering: Option<Vec<usize>>,
    /// The longest delay.
    last: f32,
    /// Lower on computers that cannot draw this in time.
    quality: f32,
}

impl Change {
    fn new(way: Vec2, leaving: Vec<Picture>, held: (Vec2, f32)) -> Self {
        Self {
            time: 0.0,
            way,
            leaving,
            held,
            entering: None,
            last: 0.0,
            quality: 1.0,
        }
    }

    /// How much of the new content is seen.
    fn arrived(&self) -> f32 {
        ramp(self.time, 0.03, 0.1)
    }

    /// The place of the old content, as a part of the way, and how visible.
    fn gone(&self, ago: f32) -> (Vec2, f32) {
        let (from, alpha) = self.held;
        let how = Spring::SPATIAL.at(self.time - ago);
        let place = from + (-self.way - from) * how;
        (place, alpha * (1.0 - ramp(self.time, 0.0, 0.12)))
    }

    /// What is seen now, to be used by the change that comes instead.
    fn interrupted(self, last: Vec<Picture>) -> (Vec<Picture>, (Vec2, f32)) {
        let arrived = self.arrived();
        if arrived < 0.5 {
            let held = self.gone(0.0);
            return (self.leaving, held);
        }
        let left = self.way * (1.0 - Spring::SPATIAL.at(self.time));
        (last, (left, arrived))
    }

    /// Only what is different moves.
    fn compare(&mut self, drawn: &[Drawn]) {
        if self.entering.is_none() {
            let known = |d: &&Drawn| !self.leaving.iter().any(|p| p.is_of(d));
            let new = drawn.iter().filter(known).map(|d| d.part).collect();
            self.entering = Some(new);
            self.leaving.retain(|p| !drawn.iter().any(|d| p.is_of(d)));
        }
    }

    fn paint(&mut self, list: &mut PaintList, drawn: &[Drawn], plate: Color32, blur: Option<Blur>) {
        let mut arriving = Vec::new();
        for new in drawn {
            if self.entering.iter().flatten().any(|part| *part == new.part) {
                arriving.push(new.pieces(list, self.way));
                for index in new.shapes.clone() {
                    list.reset_shape(ShapeIdx(index));
                }
            }
        }
        let blur = blur.map(|blur| Blur {
            quality: self.quality,
            ..blur
        });
        for picture in &self.leaving {
            let travel = picture.travel(self.way);
            let at = |_: &Run, ago| (self.gone(ago).0 * travel, 1.0);
            picture.expose(list, self.gone(0.0).1, blur, at);
        }
        for picture in &arriving {
            let travel = self.way * picture.travel(self.way);
            let at = |run: &Run, ago: f32| {
                let time = self.time - run.delay;
                let left = 1.0 - Spring::SPATIAL.at(time - ago);
                (travel * left, ramp(time - ago, 0.0, 0.12))
            };
            // Covers what is leaving.
            let color = plate.gamma_multiply(self.arrived());
            list.add(picture.area, Shape::rect_filled(picture.area, 0.0, color));
            picture.expose(list, self.arrived(), blur, at);
            let delays = picture.runs.iter().map(|r| r.delay);
            self.last = delays.fold(self.last, f32::max);
        }
    }
}

/// A place where one content is replaced by another, such as the pages.
#[derive(Default)]
pub(crate) struct Scene {
    shown: Option<usize>,
    drawn: Vec<Drawn>,
    last: Vec<Picture>,
    change: Option<Change>,
}

impl Scene {
    /// Before the content is drawn. `along` is the direction in which one
    /// follows the other: down or right.
    pub(crate) fn begin(&mut self, ctx: &Context, content: usize, along: Vec2) {
        self.drawn.clear();
        if self.shown != Some(content) {
            let way = match self.shown {
                // The first one always comes from below.
                None => vec2(0.0, 1.0),
                Some(before) if before > content => -along,
                Some(_) => along,
            };
            let last = std::mem::take(&mut self.last);
            let (leaving, held) = match self.change.take() {
                Some(change) => change.interrupted(last),
                None => (last, (Vec2::ZERO, 1.0)),
            };
            self.change = Some(Change::new(way, leaving, held));
            self.shown = Some(content);
        } else if let Some(change) = &mut self.change {
            change.time += passed(ctx);
            if ctx.input(|i| i.stable_dt) > 0.025 {
                change.quality = (change.quality * 0.6).max(0.2);
            }
            if change.time > LENGTH + change.last {
                self.change = None;
            }
        }
    }

    /// Everything since `from` belongs to one part of the scene. A part with
    /// the same content as before does not move.
    pub(crate) fn drew(&mut self, ui: &Ui, part: usize, content: usize, area: Rect, from: usize) {
        if !choice(ui.ctx()).animations {
            return;
        }
        let (layer, shapes) = (ui.layer_id(), from..mark(ui));
        let mut groups: Vec<Group> = with_groups(ui.ctx(), |all| {
            let inside = |g: &Group| g.layer == layer && g.shapes.start >= from;
            let found = all.iter().filter(|g| inside(g)).cloned().collect();
            all.retain(|g| !inside(g));
            found
        });
        groups.sort_by_key(|g| g.shapes.start);
        self.drawn.push(Drawn {
            part,
            content,
            area,
            shapes,
            groups,
        });
    }

    /// After all the parts. `plate` is the color behind them.
    pub(crate) fn finish(&mut self, ui: &Ui, plate: Color32) {
        let (ctx, layer) = (ui.ctx(), ui.layer_id());
        let choice = choice(ctx);
        if !choice.animations {
            self.last.clear();
            self.change = None;
            return;
        }
        let blur = choice.blur.then_some(Blur {
            quality: 1.0,
            pixel: 1.0 / ctx.pixels_per_point(),
        });
        let (drawn, change) = (&self.drawn, &mut self.change);
        self.last = ctx.graphics_mut(|graphics| {
            let list = graphics.entry(layer);
            let last = drawn.iter().map(|d| d.whole(list)).collect();
            if let Some(change) = change {
                change.compare(drawn);
                change.paint(list, drawn, plate, blur);
            }
            last
        });
        if self.change.is_some() {
            ctx.request_repaint();
        }
    }
}

/// The dialogs, which grow into place and shrink away.
pub(crate) struct Curtain<K> {
    shown: Option<K>,
    time: f32,
    /// There was no dialog before, so the background gets dark too.
    alone: bool,
    last: Vec<ClippedShape>,
    leaving: Vec<ClippedShape>,
}

impl<K> Default for Curtain<K> {
    fn default() -> Self {
        Self {
            shown: None,
            time: 0.0,
            alone: true,
            last: Vec::new(),
            leaving: Vec::new(),
        }
    }
}

impl<K: PartialEq> Curtain<K> {
    /// After the dialog is drawn, or when there is none.
    pub(crate) fn draw(&mut self, ctx: &Context, dialog: Option<(K, LayerId)>) {
        let (key, layer) = dialog.unzip();
        if key == self.shown {
            self.time += passed(ctx);
        } else {
            self.alone = self.shown.is_none();
            self.shown = key;
            self.time = 0.0;
            self.leaving = std::mem::take(&mut self.last);
        }
        if !choice(ctx).animations {
            self.last.clear();
            self.leaving.clear();
            return;
        }
        if let Some(layer) = layer {
            self.arrive(ctx, layer);
        }
        self.leave(ctx, layer.is_some());
    }

    fn arrive(&mut self, ctx: &Context, layer: LayerId) {
        let screen = ctx.content_rect();
        let how = around(
            screen.center(),
            lerp(0.88..=1.0, Spring::SPATIAL.at(self.time)),
        );
        let alpha = ramp(self.time, 0.0, 0.12);
        let moving = self.time < LENGTH;
        self.last = ctx.graphics_mut(|graphics| {
            let list = graphics.entry(layer);
            let last = list.all_entries().cloned().collect();
            for index in (0..list.next_idx().0).filter(|_| moving) {
                list.mutate_shape(ShapeIdx(index), |shape| {
                    if !is_backdrop(shape, screen) {
                        shape.clip_rect = how.mul_rect(shape.clip_rect);
                        place(shape, how);
                        fade(&mut shape.shape, alpha);
                    } else if self.alone {
                        fade(&mut shape.shape, alpha);
                    }
                });
            }
            last
        });
        if moving {
            ctx.request_repaint();
        }
    }

    fn leave(&mut self, ctx: &Context, replaced: bool) {
        let how = ramp(self.time, 0.0, 0.14);
        if how >= 1.0 {
            self.leaving.clear();
        }
        if self.leaving.is_empty() {
            return;
        }
        let screen = ctx.content_rect();
        let smaller = around(screen.center(), lerp(1.0..=0.94, how));
        // Below the dialog that takes its place.
        let layer = LayerId::new(Order::Middle, Id::unique("leaving-dialog"));
        ctx.graphics_mut(|graphics| {
            let list = graphics.entry(layer);
            for original in &self.leaving {
                let mut copy = original.clone();
                if !is_backdrop(&copy, screen) {
                    copy.clip_rect = smaller.mul_rect(copy.clip_rect);
                    place(&mut copy, smaller);
                } else if replaced {
                    continue;
                }
                fade(&mut copy.shape, 1.0 - how);
                let after = copy.transform_after_tessellation;
                let index = list.add(copy.clip_rect, copy.shape);
                list.mutate_shape(index, |s| s.transform_after_tessellation = after);
            }
        });
        ctx.request_repaint();
    }
}

/// The dark layer between a dialog and the window.
fn is_backdrop(shape: &ClippedShape, screen: Rect) -> bool {
    matches!(&shape.shape, Shape::Rect(r) if r.rect.contains_rect(screen))
}

/// Finds the letters of a text again.
fn rewrite(ctx: &Context, shape: &mut Shape) {
    match shape {
        Shape::Text(text) => {
            let job = (*text.galley.job).clone();
            text.galley = ctx.fonts_mut(|fonts| fonts.layout_job(job));
        }
        Shape::Vec(shapes) => shapes.iter_mut().for_each(|s| rewrite(ctx, s)),
        _ => {}
    }
}

/// Goes from the old colors to the new ones when the theme changes.
pub(crate) struct Crossfade<K> {
    look: Option<K>,
    time: f32,
    last: Vec<ClippedShape>,
    leaving: Vec<ClippedShape>,
}

impl<K> Default for Crossfade<K> {
    fn default() -> Self {
        Self {
            look: None,
            time: 0.0,
            last: Vec::new(),
            leaving: Vec::new(),
        }
    }
}

impl<K: PartialEq> Crossfade<K> {
    /// After everything in the layer of `ui` is drawn.
    pub(crate) fn finish(&mut self, ui: &Ui, look: K) {
        let (ctx, layer) = (ui.ctx(), ui.layer_id());
        if self.look.as_ref() == Some(&look) {
            self.time += passed(ctx);
        } else {
            if self.look.is_some() {
                self.leaving = std::mem::take(&mut self.last);
            }
            self.look = Some(look);
            self.time = 0.0;
        }
        let how = ramp(self.time, 0.0, 0.25);
        if how >= 1.0 {
            self.leaving.clear();
        }
        if !choice(ctx).animations {
            self.last.clear();
            self.leaving.clear();
            return;
        }
        // Another theme has other letters, and the old ones are gone.
        self.leaving
            .iter_mut()
            .for_each(|s| rewrite(ctx, &mut s.shape));
        ctx.graphics_mut(|graphics| {
            let list = graphics.entry(layer);
            // In the middle of another movement there are too many.
            if list.next_idx().0 <= MOST_SHAPES / 4 {
                self.last = list.all_entries().cloned().collect();
            }
            for original in &self.leaving {
                let mut copy = original.clone();
                fade(&mut copy.shape, 1.0 - how);
                list.add(copy.clip_rect, copy.shape);
            }
        });
        if !self.leaving.is_empty() {
            ctx.request_repaint();
        }
    }
}

#[cfg(test)]
mod tests {
    use eframe::egui::{RawInput, ViewportId};

    use super::*;

    const DOWN: Vec2 = vec2(0.0, 1.0);

    #[test]
    fn springs_arrive_and_do_not_depend_on_the_frame_rate() {
        for spring in [
            Spring::SPATIAL,
            Spring::FAST,
            Spring::SLOW,
            Spring::EFFECTS,
            Spring::SLOW_EFFECTS,
        ] {
            assert_eq!(spring.at(0.0), 0.0);
            assert!((spring.at(1.0) - 1.0).abs() < 0.001, "{spring:?}");
            let once = spring.step(-1.0, 3.0, 0.1);
            let mut often = (-1.0, 3.0);
            for _ in 0..100 {
                often = spring.step(often.0, often.1, 0.001);
            }
            assert!((once.0 - often.0).abs() < 0.001, "{spring:?}");
            assert!((once.1 - often.1).abs() < 0.02, "{spring:?}");
        }
        let highest = |spring: Spring| {
            let times = (0..1000).map(|ms| spring.at(ms as f32 / 1000.0));
            times.fold(0.0, f32::max)
        };
        assert!(highest(Spring::FAST) > 1.05, "it goes a little too far");
        assert!(highest(Spring::EFFECTS) <= 1.0, "a color cannot");
    }

    #[test]
    fn copies_together_are_as_strong_as_one() {
        for alpha in [0.2, 0.7, 1.0] {
            assert_eq!(share(alpha, 1), alpha);
            for samples in 2..=MOST_SAMPLES {
                let one = share(alpha, samples);
                let all = 1.0 - (1.0 - one).powi(samples as i32);
                assert!((all - 0.94 * alpha).abs() < 0.001, "{samples}: {all}");
            }
        }
    }

    /// How opaque a mesh of columns is at a height.
    fn seen(mesh: &Mesh, column: usize, y: f32) -> f32 {
        let line = &mesh.vertices[column * 4..column * 4 + 4];
        let opacity = |index: usize| f32::from(line[index].color.a()) / 255.0;
        for index in 0..3 {
            let (from, to) = (line[index].pos.y, line[index + 1].pos.y);
            if (from..to).contains(&y) {
                let part = (y - from) / (to - from);
                return lerp(opacity(index)..=opacity(index + 1), part);
            }
        }
        0.0
    }

    #[test]
    fn a_blurred_card_is_the_average_of_its_places() {
        let everywhere = Rect::from_min_size(Pos2::ZERO, vec2(400.0, 400.0));
        for height in [100.0, 10.0] {
            let card = Rect::from_min_size(pos2(20.0, 100.0), vec2(60.0, height));
            let mut shape = ClippedShape {
                clip_rect: everywhere,
                shape: Shape::rect_filled(card, 0.0, Color32::WHITE),
                transform_after_tessellation: TSTransform::IDENTITY,
            };
            let (to, path) = (vec2(0.0, 30.0), vec2(0.0, 40.0));
            let mesh = smear(&shape, to, path, 1.0, 1.0).unwrap();
            assert!(mesh.is_valid());
            for y in 60..300 {
                let y = y as f32 + 0.5;
                let places = (0..400).map(|i| (i as f32 + 0.5) / 400.0);
                let there = places.filter(|p| {
                    let moved = card.translate(to + path * *p);
                    (moved.top()..moved.bottom()).contains(&y)
                });
                let fair = there.count() as f32 / 400.0;
                assert!((seen(&mesh, 0, y) - fair).abs() < 0.03, "{height} {y}");
            }
            // The other way round, it is the same picture lying down.
            let lie = |r: Rect| Rect::from_min_size(pos2(r.min.y, r.min.x), r.size().yx());
            shape.shape = Shape::rect_filled(lie(card), 0.0, Color32::WHITE);
            let lying = smear(&shape, to.yx(), path.yx(), 1.0, 1.0).unwrap();
            for (a, b) in mesh.vertices.iter().zip(&lying.vertices) {
                assert_eq!((a.pos.x, a.pos.y, a.color), (b.pos.y, b.pos.x, b.color));
            }
            // Round corners stay inside of it, and what was cut stays cut.
            shape.shape = Shape::rect_filled(card, 20.0, Color32::WHITE);
            shape.clip_rect = Rect::from_min_max(Pos2::ZERO, pos2(400.0, 105.0));
            let round = smear(&shape, to, path, 1.0, 1.0).unwrap();
            assert!(round.vertices.len() > mesh.vertices.len());
            let bounds = round.calc_bounds();
            assert!(mesh.calc_bounds().contains_rect(bounds));
            assert_eq!(bounds.bottom(), 105.0 + to.y + path.y);
        }
        // Not along one of the axes, or not a plain rectangle.
        let mut shape = ClippedShape {
            clip_rect: everywhere,
            shape: Shape::rect_filled(everywhere, 0.0, Color32::WHITE),
            transform_after_tessellation: TSTransform::IDENTITY,
        };
        assert!(smear(&shape, Vec2::ZERO, vec2(9.0, 9.0), 1.0, 1.0).is_none());
        shape.shape = Shape::circle_filled(Pos2::ZERO, 9.0, Color32::WHITE);
        assert!(smear(&shape, Vec2::ZERO, DOWN, 1.0, 1.0).is_none());
    }

    struct Film {
        ctx: Context,
        scene: Scene,
        page: usize,
        /// Seen in the last frame.
        circles: usize,
    }

    /// The left side of the squares and how opaque they are.
    type Squares = Vec<(f32, u8)>;

    impl Film {
        fn new(animations: bool, blur: bool) -> Self {
            let ctx = Context::default();
            select(&ctx, animations, blur);
            Self {
                ctx,
                scene: Scene::default(),
                page: 0,
                circles: 0,
            }
        }

        /// The squares of the pages, the ones of what stays, and whether there
        /// is more to come.
        fn frame(&mut self) -> (Squares, Squares, bool) {
            let input = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(400.0, 400.0))),
                ..RawInput::default()
            };
            let mut output = self.ctx.run_ui(input, |ui| {
                begin_frame(ui.ctx());
                self.scene.begin(ui.ctx(), self.page, DOWN);
                for (part, content, x, size) in [(0, 0, 0.0, 30.0), (1, self.page, 100.0, 50.0)] {
                    let from = mark(ui);
                    let area = Rect::from_min_size(pos2(x, 0.0), vec2(100.0, 400.0));
                    let square = Rect::from_min_size(pos2(x + 10.0, 100.0), vec2(size, size));
                    ui.painter().rect_filled(square, 0.0, Color32::WHITE);
                    // Drawn as copies when it is blurred.
                    ui.painter()
                        .circle_filled(square.center(), 5.0, Color32::WHITE);
                    self.scene.drew(ui, part, content, area, from);
                }
                self.scene.finish(ui, Color32::BLACK);
            });
            // Nothing is painted here.
            output.textures_delta.clear();
            let circles = output.shapes.iter().map(|s| &s.shape);
            self.circles = circles.filter(|s| matches!(s, Shape::Circle(_))).count();
            let find = |size: f32| {
                output
                    .shapes
                    .iter()
                    .filter_map(|s| match &s.shape {
                        Shape::Rect(r) if r.rect.width() == size => {
                            let at = s.transform_after_tessellation * r.rect.min;
                            Some((at.y, r.fill.a()))
                        }
                        _ => None,
                    })
                    .collect()
            };
            let delay = output.viewport_output[&ViewportId::ROOT].repaint_delay;
            (find(50.0), find(30.0), delay.is_zero())
        }

        fn rest(&mut self) {
            for _ in 0..90 {
                self.frame();
            }
            assert_eq!(
                self.frame(),
                (vec![(100.0, 255)], vec![(100.0, 255)], false)
            );
        }
    }

    #[test]
    fn a_page_slides_in_and_comes_to_rest() {
        let mut film = Film::new(true, false);
        film.rest();
        film.page = 1;
        let (first, still, more) = film.frame();
        assert_eq!(first, [(100.0, 255)], "nothing jumps");
        assert_eq!(still, [(100.0, 255)]);
        assert!(more);
        // The new one is not seen in the first moments.
        film.frame();
        film.frame();
        let mut before = f32::INFINITY;
        for _ in 0..5 {
            let (squares, still, _) = film.frame();
            assert_eq!(still, [(100.0, 255)], "what is the same does not move");
            assert!(squares.len() <= 2, "the old one and the new one");
            let (new, _) = *squares.last().unwrap();
            assert!(new < before, "{new} is not closer than {before}");
            before = new;
        }
        assert!(before > 100.0, "it comes from below");
        film.rest();
    }

    #[test]
    fn what_moves_fast_is_blurred() {
        let mut film = Film::new(true, true);
        film.rest();
        film.page = 1;
        let mut most = 0;
        for _ in 0..8 {
            film.frame();
            most = most.max(film.circles);
        }
        assert!(most > 8, "only {most} copies");
        // Back in the middle of it, from where it is.
        film.page = 0;
        film.frame();
        film.rest();
    }

    #[test]
    fn nothing_moves_without_animations() {
        let mut film = Film::new(false, true);
        for page in [0, 1, 0] {
            film.page = page;
            let (new, still, _) = film.frame();
            assert_eq!((new, still), (vec![(100.0, 255)], vec![(100.0, 255)]));
        }
        let id = Id::unique("test");
        assert_eq!(follow(&film.ctx, id, 0.0, Spring::FAST), 0.0);
        assert_eq!(follow(&film.ctx, id, 1.0, Spring::FAST), 1.0);
    }
}
