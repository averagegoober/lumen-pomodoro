use crate::{
    render::Glass,
    timer::{Mode, Timer},
};
use egui::*;
use std::{
    f32::consts::TAU,
    time::{Duration, Instant},
};
use winit::{
    dpi::LogicalSize,
    window::{Window, WindowLevel},
};
const WHITE: Color32 = Color32::from_rgb(246, 251, 255);
const MUTED: Color32 = Color32::from_rgb(199, 216, 235);
const INK: Color32 = Color32::from_rgb(10, 31, 48);
fn label(p: &Painter, c: Pos2, text: impl ToString, size: f32, color: Color32) {
    p.text(
        c,
        Align2::CENTER_CENTER,
        text,
        FontId::proportional(size),
        color,
    );
}
fn spring(ctx: &Context, id: Id, target: f32) -> f32 {
    let dt = ctx.input(|i| i.stable_dt).clamp(0.001, 0.033);
    let (mut x, mut v) = ctx
        .data_mut(|d| d.get_temp::<(f32, f32)>(id))
        .unwrap_or_default();
    for _ in 0..4 {
        v += ((target - x) * 620. - v * 40.) * dt / 4.;
        x += v * dt / 4.
    }
    if (x - target).abs() + v.abs() > 0.003 {
        ctx.request_repaint()
    } else {
        x = target;
        v = 0.
    }
    ctx.data_mut(|d| d.insert_temp(id, (x, v)));
    x
}
fn button(ui: &Ui, c: Pos2, size: Vec2, name: &str, active: bool) -> bool {
    let accent = ui.visuals().hyperlink_color;
    let id = Id::unique(name);
    let r = ui
        .interact(Rect::from_center_size(c, size), id, Sense::click())
        .on_hover_cursor(CursorIcon::PointingHand);
    let a = spring(
        ui.ctx(),
        id,
        if r.is_pointer_button_down_on() {
            -1.
        } else if r.hovered() {
            1.
        } else {
            0.
        },
    );
    let p = ui.painter();
    let primary = matches!(name, "Start" | "Resume" | "Pause" | "Done");
    let fill = if primary {
        accent.lerp_to_gamma(WHITE, a.max(0.) * 0.25)
    } else {
        Color32::from_white_alpha((if size.y > 40. { 22. } else { 0. } + a.abs() * 28.) as u8)
    };
    let rect = Rect::from_center_size(c, size * (1. + a * 0.045));
    p.rect_filled(rect, (size.y / 2.) as u8, fill);
    let col = if primary {
        INK
    } else if active {
        accent
    } else {
        WHITE
    };
    let s = Stroke::new(1.65, col);
    let pt = |x: f32, y: f32| c + vec2(x, y) * (1. + a * 0.11);
    let line = |a, b| {
        p.line_segment([a, b], s);
    };
    let triangle = |x| {
        p.add(Shape::convex_polygon(
            vec![pt(x, -7.), pt(x + 11., 0.), pt(x, 7.)],
            col,
            Stroke::NONE,
        ));
    };
    match name {
        "Exit" => {
            line(pt(-5., -5.), pt(5., 5.));
            line(pt(-5., 5.), pt(5., -5.))
        }
        "Minimize" => line(pt(-6., 2.), pt(6., 2.)),
        "Compact" | "Expand" => {
            p.rect_stroke(
                Rect::from_center_size(c, vec2(16., 13.)),
                3,
                s,
                StrokeKind::Middle,
            );
            p.rect_filled(Rect::from_center_size(pt(3., 2.), vec2(6., 5.)), 1, col);
        }
        "Pin" => {
            p.add(Shape::line(
                vec![
                    pt(-5., -7.),
                    pt(5., -7.),
                    pt(4., -7.),
                    pt(4., -1.),
                    pt(7., 2.),
                    pt(-7., 2.),
                    pt(-4., -1.),
                    pt(-4., -7.),
                ],
                s,
            ));
            line(pt(0., 2.), pt(0., 8.))
        }
        "Settings" => {
            for (y, x) in [(-5., -3.), (1., 4.), (7., -1.)] {
                line(pt(-8., y), pt(x - 2., y));
                line(pt(x + 2., y), pt(8., y));
                p.circle_stroke(pt(x, y), 2., s);
            }
        }
        "Skip" => {
            triangle(-7.);
            line(pt(7., -7.), pt(7., 7.))
        }
        "Reset" => {
            p.add(Shape::line(
                (0..41)
                    .map(|i| c + Vec2::angled(-2.7 + i as f32 * 0.14) * 8.)
                    .collect(),
                s,
            ));
            line(pt(-8., -9.), pt(-8., -3.));
            line(pt(-8., -3.), pt(-2., -3.))
        }
        "Start" | "Pause" | "Resume" => {
            let x = if name == "Resume" { -42. } else { -32. };
            if name == "Pause" {
                for j in [x, x + 7.] {
                    p.rect_filled(Rect::from_center_size(pt(j, 0.), vec2(4., 14.)), 1, col);
                }
            } else {
                triangle(x)
            }
            label(p, c + vec2(10., 0.), name, 18., col)
        }
        _ => label(p, c, name, 18., col),
    }
    if !primary {
        r.clone().on_hover_text(name);
    }
    r.clicked()
}
#[derive(serde::Serialize, serde::Deserialize, Clone, PartialEq)]
#[serde(default)]
pub struct Data {
    pub rgb: [u8; 3],
    pub mode: Mode,
    pub elapsed: Duration,
    pub minutes: [u32; 3],
    pub every: u32,
    pub task: String,
    pub compact: bool,
    pub pin: bool,
    pub today: Duration,
    pub day: String,
    pub count: u32,
}
impl Default for Data {
    fn default() -> Self {
        Self {
            rgb: [124, 246, 224],
            mode: Mode::Focus,
            elapsed: Duration::ZERO,
            minutes: [25, 5, 15],
            every: 4,
            task: String::new(),
            compact: false,
            pin: false,
            today: Duration::ZERO,
            day: String::new(),
            count: 0,
        }
    }
}
#[derive(Default)]
pub struct Panel {
    pub timer: Timer,
    pub data: Data,
    pub exit: bool,
    pub hide: bool,
    pub save_failed: bool,
    pub settings: bool,
}
impl Panel {
    pub fn length(&self) -> Duration {
        Duration::from_secs(self.data.minutes[self.timer.mode as usize] as u64 * 60)
    }
    pub fn tick(&mut self, now: Instant) -> bool {
        let (credit, done) = self.timer.tick(now, self.length(), self.data.every);
        self.data.today = self.data.today.saturating_add(credit);
        done
    }
    pub fn show(&mut self, ui: &mut Ui, w: &Window, glass: &Glass) {
        let small = self.data.compact;
        let x = ui.max_rect().center().x;
        let phase = spring(
            ui.ctx(),
            Id::unique("phase"),
            (self.timer.mode != Mode::Focus) as u8 as f32,
        );
        let [r, g, b] = self.data.rgb;
        let mut accent = Color32::from_rgb(r, g, b);
        if 0.21 * r as f32 + 0.72 * g as f32 + 0.07 * (b as f32) < 158. {
            accent = accent.lerp_to_gamma(WHITE, 0.54)
        }
        ui.visuals_mut().selection.bg_fill = accent.gamma_multiply(0.5);
        ui.visuals_mut().hyperlink_color = accent;
        glass.draw(ui, phase, self.data.rgb);
        let p = ui.painter().clone();
        let at = |y| pos2(x, y);
        let icon = |x, name, on| button(ui, pos2(x, 40.), Vec2::splat(32.), name, on);
        if ui
            .interact(
                Rect::from_min_max(pos2(16., 16.), pos2(x * 2. - 184., 64.)),
                Id::unique("drag"),
                Sense::drag(),
            )
            .drag_started()
        {
            let _ = w.drag_window();
        }
        for j in 0..3 {
            p.line_segment(
                [
                    pos2(32. + j as f32 * 6., 45.),
                    pos2(36. + j as f32 * 6., 35.),
                ],
                Stroke::new(3., accent),
            );
        }
        if !small {
            label(&p, pos2(92., 40.), "Lumen", 19., WHITE);
        }
        if icon(2. * x - 40., "Exit", false) {
            self.exit = true
        }
        if icon(2. * x - 72., "Minimize", false) {
            self.hide = true
        }
        if icon(
            2. * x - 104.,
            if small { "Expand" } else { "Compact" },
            false,
        ) {
            self.data.compact = !small;
            self.settings = false;
            let _ = w.request_inner_size(if small {
                LogicalSize::new(400., 560.)
            } else {
                LogicalSize::new(272., 344.)
            });
        }
        if icon(2. * x - 136., "Pin", self.data.pin) {
            self.data.pin = !self.data.pin;
            w.set_window_level(if self.data.pin {
                WindowLevel::AlwaysOnTop
            } else {
                WindowLevel::Normal
            })
        }
        if !small && icon(2. * x - 168., "Settings", self.settings) {
            self.settings = !self.settings
        }
        if self.save_failed {
            label(
                &p,
                at(if small { 264. } else { 536. }),
                "Could not save changes",
                12.,
                WHITE,
            );
        }
        if self.settings {
            label(&p, at(96.), "Timer settings", 26., WHITE);
            for (i, name) in ["Focus", "Short break", "Long break", "Long break every"]
                .iter()
                .enumerate()
            {
                let y = 152. + i as f32 * 56.;
                p.text(
                    pos2(40., y),
                    Align2::LEFT_CENTER,
                    name,
                    FontId::proportional(17.),
                    WHITE,
                );
                let val = if i == 3 {
                    &mut self.data.every
                } else {
                    &mut self.data.minutes[i]
                };
                let range = if i == 3 { 1..=12 } else { 1..=99 };
                if ui
                    .place(
                        Rect::from_center_size(pos2(264., y), vec2(56., 32.)),
                        DragValue::new(val).range(range),
                    )
                    .changed()
                {
                    if i == self.timer.mode as usize {
                        self.timer.reset()
                    }
                    if i == 3 {
                        self.timer.count = self.timer.count.min(if self.timer.mode == Mode::Long {
                            self.data.every
                        } else {
                            self.data.every - 1
                        });
                    }
                }
                label(
                    &p,
                    pos2(328., y),
                    if i == 3 { "sessions" } else { "min" },
                    14.,
                    MUTED,
                );
            }
            p.text(
                pos2(40., 376.),
                Align2::LEFT_CENTER,
                "Color",
                FontId::proportional(17.),
                WHITE,
            );
            for (i, rgb) in [
                [124, 246, 224],
                [134, 189, 255],
                [193, 157, 255],
                [255, 149, 178],
                [255, 193, 114],
            ]
            .into_iter()
            .enumerate()
            {
                let center = pos2(136. + i as f32 * 32., 376.);
                let [r, g, b] = rgb;
                p.circle_filled(center, 10., Color32::from_rgb(r, g, b));
                if self.data.rgb == rgb {
                    p.circle_stroke(center, 13., Stroke::new(1.5, WHITE));
                }
                if ui
                    .interact(
                        Rect::from_center_size(center, Vec2::splat(30.)),
                        Id::unique(("color", i)),
                        Sense::click(),
                    )
                    .on_hover_cursor(CursorIcon::PointingHand)
                    .clicked()
                {
                    self.data.rgb = rgb;
                }
            }
            ui.scope_builder(
                UiBuilder::new().max_rect(Rect::from_center_size(pos2(328., 376.), vec2(56., 24.))),
                |ui| {
                    ui.color_edit_button_srgb(&mut self.data.rgb)
                        .on_hover_text("Custom color");
                },
            );
            label(
                &p,
                at(432.),
                "Editing the current duration resets its timer.",
                14.,
                MUTED,
            );
            if button(ui, at(488.), vec2(160., 48.), "Done", false) {
                self.settings = false
            }
            return;
        }
        if !small {
            ui.visuals_mut().weak_text_color = Some(MUTED);
            ui.place(
                Rect::from_center_size(at(88.), vec2(304., 32.)),
                TextEdit::singleline(&mut self.data.task)
                    .font(FontId::proportional(18.))
                    .hint_text("Add a task…")
                    .char_limit(100)
                    .frame(Frame::NONE)
                    .align(Align2::CENTER_CENTER)
                    .text_color(WHITE),
            );
        }
        let c = at(if small { 160. } else { 264. });
        let scale = if small { 0.66 } else { 1. };
        let radius = (128. + phase * 2.) * scale;
        let remain = self.length().saturating_sub(self.timer.elapsed);
        let progress = remain.as_secs_f32() / self.length().as_secs_f32();
        let point = |f: f32| c + Vec2::angled((f - 0.25) * TAU) * radius;
        p.add(Shape::line(
            (0..=120).map(|i| point(i as f32 / 120.)).collect(),
            Stroke::new(8. * scale, Color32::from_white_alpha(32)),
        ));
        for i in 0..120 {
            let f = i as f32 / 120.;
            if f >= progress {
                break;
            }
            let color = accent.lerp_to_gamma(
                if self.data.rgb == [124, 246, 224] {
                    Color32::from_rgb(186, 155, 255)
                } else {
                    accent.lerp_to_gamma(WHITE, 0.57)
                },
                (0.5 - 0.5 * (TAU * f).cos()) * (1. - phase * 0.68),
            );
            p.line_segment(
                [point(f), point(((i + 1) as f32 / 120.).min(progress))],
                Stroke::new(8. * scale, color),
            );
        }
        p.circle_filled(point(progress), 6. * scale, WHITE);
        let mode = match self.timer.mode {
            Mode::Focus => "F O C U S",
            Mode::Short => "Short break",
            Mode::Long => "Long break",
        };
        label(
            &p,
            c - vec2(0., 56. * scale),
            mode,
            15. * scale.max(0.86),
            accent,
        );
        let sec = remain.as_secs_f64().ceil() as u64;
        for (ch, offset) in format!("{:02}:{:02}", sec / 60, sec % 60)
            .chars()
            .zip([-76., -32., 0., 32., 76.])
        {
            label(&p, c + vec2(offset * scale, 0.), ch, 76. * scale, WHITE)
        }
        let n = self.data.every;
        let step = 16. * scale;
        for i in 0..n {
            let pos = c + vec2((i as f32 - (n - 1) as f32 / 2.) * step, 64. * scale);
            if i < self.timer.count {
                p.circle_filled(pos, 4. * scale, accent);
            } else {
                p.circle_stroke(pos, 3.5 * scale, Stroke::new(1.4, MUTED));
            }
        }
        let y = if small { 288. } else { 456. };
        let side = if small { 88. } else { 120. };
        if button(ui, at(y) - vec2(side, 0.), Vec2::splat(48.), "Reset", false) {
            self.timer.reset()
        }
        if button(ui, at(y) + vec2(side, 0.), Vec2::splat(48.), "Skip", false) {
            self.timer.advance(false, n)
        }
        if button(
            ui,
            at(y),
            vec2(if small { 120. } else { 160. }, 48.),
            if self.timer.running() {
                "Pause"
            } else if self.timer.elapsed.is_zero() {
                "Start"
            } else {
                "Resume"
            },
            false,
        ) {
            self.timer.toggle(Instant::now())
        }
        if !small {
            let t = self.data.today.as_secs();
            let total = if t > 0 && t < 60 {
                format!("{t}s")
            } else {
                format!("{:02}h {:02}m", t / 3600, t / 60 % 60)
            };
            label(
                &p,
                at(512.),
                format!("Focused today    {total}"),
                16.,
                MUTED,
            );
        }
    }
}
