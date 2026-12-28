use super::{language::Language, Screen, ACCENT};
use eframe::egui::{self, pos2, vec2, Color32, Key, Rect, ViewportCommand};

pub struct Picker {
    monitor: Screen,
    selection: Option<(egui::Pos2, egui::Pos2)>,
    opening: bool,
    pub returning: bool,
}

pub enum Outcome {
    Selecting,
    Cancel,
    Apply(Screen),
}

// AppKit reports display bounds in points, Windows reports physical pixels.
fn crop(rect: Rect, monitor: Screen) -> Option<Screen> {
    let edge = |v: f32, axis: usize| (v.round() as i32 - monitor[axis]).clamp(0, monitor[axis + 2]);
    let x = edge(rect.left(), 0);
    let y = edge(rect.top(), 1);
    let w = edge(rect.right(), 0) - x;
    let h = edge(rect.bottom(), 1) - y;
    (w >= 30 && h >= 30).then_some([x, y, w, h])
}

impl Picker {
    pub fn new(monitor: Screen) -> Self {
        Self {
            monitor,
            selection: None,
            opening: true,
            returning: false,
        }
    }

    pub fn show(&mut self, ctx: &egui::Context, screens: &[Screen], lang: Language) -> Outcome {
        let [x, y, w, h] = self.monitor.map(|v| v as f32);
        let target = Rect::from_min_size(pos2(x, y), vec2(w, h));
        let builder = egui::ViewportBuilder::default()
            .with_title("Kindle Tablet · Canvas")
            .with_decorations(false)
            .with_resizable(false)
            .with_has_shadow(false)
            .with_transparent(true)
            .with_always_on_top()
            .with_taskbar(false)
            .with_position(target.min / ctx.zoom_factor())
            .with_inner_size(target.size() / ctx.zoom_factor());

        ctx.show_viewport_immediate(
            egui::ViewportId::from_hash_of("canvas-picker"),
            builder,
            |ui, _| {
                if self.returning || !screens.contains(&self.monitor) {
                    ui.ctx().send_viewport_cmd(ViewportCommand::Visible(false));
                    Outcome::Cancel
                } else {
                    self.overlay(ui, target, lang)
                }
            },
        )
    }

    fn overlay(&mut self, ui: &mut egui::Ui, target: Rect, lang: Language) -> Outcome {
        let ctx = ui.ctx();
        if ui.input(|i| i.viewport().close_requested() || i.key_pressed(Key::Escape)) {
            return Outcome::Cancel;
        }
        let scale = if cfg!(windows) {
            ctx.pixels_per_point()
        } else {
            ctx.zoom_factor()
        };
        let bounds = ui.input(|i| i.viewport_rect());
        let origin = ui
            .input(|i| i.viewport().inner_rect)
            .map_or(target.min / scale, |r| r.min);
        if self.opening {
            ctx.send_viewport_cmd(ViewportCommand::Focus);
            self.opening = false;
        }
        #[cfg(windows)]
        {
            if (origin * scale).distance(target.min) > 1. {
                ctx.send_viewport_cmd(ViewportCommand::OuterPosition(target.min / scale));
            }
            if (bounds.size() * scale - target.size()).length() > 1. {
                ctx.send_viewport_cmd(ViewportCommand::InnerSize(target.size() / scale));
            }
        }

        let drag = ui
            .interact(bounds, ui.id().with("region"), egui::Sense::drag())
            .on_hover_cursor(egui::CursorIcon::Crosshair);
        if drag.dragged() || drag.drag_stopped() {
            let start = ui
                .input(|i| i.pointer.press_origin())
                .or_else(|| self.selection.map(|(a, _)| a));
            if let (Some(a), Some(b)) = (start, drag.interact_pointer_pos()) {
                self.selection = Some((bounds.clamp(a), bounds.clamp(b)));
            }
        }
        let rect = self.selection.map(|(a, b)| Rect::from_two_pos(a, b));
        let result = rect.and_then(|r| crop(r.translate(origin.to_vec2()) * scale, self.monitor));
        let painter = ui.painter();
        let shade = Color32::from_black_alpha(120);
        if let Some(r) = rect {
            for part in [
                bounds.with_max_y(r.top()),
                bounds.with_min_y(r.bottom()),
                Rect::from_min_max(pos2(bounds.left(), r.top()), r.left_bottom()),
                Rect::from_min_max(r.right_top(), pos2(bounds.right(), r.bottom())),
            ] {
                painter.rect_filled(part, 0., shade);
            }
            painter.rect_filled(r, 0., Color32::from_black_alpha(2));
            painter.rect_stroke(
                r,
                0.,
                (
                    2.,
                    if result.is_some() {
                        ACCENT
                    } else {
                        Color32::LIGHT_RED
                    },
                ),
                egui::StrokeKind::Inside,
            );
        } else {
            painter.rect_filled(bounds, 0., shade);
        }

        let mut apply = ui.input(|i| i.key_pressed(Key::Enter));
        let mut cancel = false;
        let anchor = rect.map_or(bounds.center_top() + vec2(0., 42.), |r| {
            r.center_bottom() + vec2(0., 10.)
        });
        egui::Area::new("canvas-actions".into())
            .pivot(egui::Align2::CENTER_TOP)
            .fixed_pos(anchor)
            .constrain_to(bounds.shrink(6.))
            .show(ctx, |ui| {
                egui::Frame::popup(ui.style()).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        if let Some([_, _, w, h]) = result {
                            ui.strong(format!("{w} × {h}"));
                        } else if self.selection.is_some() {
                            ui.label(lang.text("Minimum size is 30 × 30"));
                        } else {
                            ui.label(lang.text("Drag to select the canvas"));
                        }
                        if result.is_some() {
                            apply |= ui.button(lang.text("Apply (Enter)")).clicked();
                        }
                        cancel = ui.button(lang.text("Cancel (Esc)")).clicked();
                    });
                });
            });
        if cancel {
            Outcome::Cancel
        } else if apply && !drag.dragged() {
            result.map_or(Outcome::Selecting, Outcome::Apply)
        } else {
            Outcome::Selecting
        }
    }
}

#[test]
fn reverse_drag_on_left_display_clips_to_edges() {
    let monitor = [-1512, -9, 1512, 982];
    let rect = Rect::from_two_pos(pos2(40., 800.), pos2(-1400., -50.));
    assert_eq!(crop(rect, monitor), Some([112, 0, 1400, 809]));
    assert_eq!(crop(rect, [0, 0, 1920, 1200]), Some([0, 0, 40, 800]));
}

#[test]
fn scaled_selection_enforces_minimum_in_display_units() {
    let monitor = [1920, 0, 2560, 1440];
    let rect = Rect::from_min_size(pos2(1300., 50.), vec2(20., 40.));
    assert_eq!(crop(rect * 1.5, monitor), Some([30, 75, 30, 60]));
    assert_eq!(crop(rect * 1.4, monitor), None);
}

#[test]
fn drag_then_confirm_below_selection() {
    use egui::{Event, PointerButton, RawInput};
    let ctx = egui::Context::default();
    let bounds = Rect::from_min_size(egui::Pos2::ZERO, vec2(1000., 800.));
    let mut picker = Picker::new([0, 0, 1000, 800]);
    let mut frame = |events| {
        let mut outcome = Outcome::Selecting;
        let mut output = ctx.run_ui(
            RawInput {
                screen_rect: Some(bounds),
                events,
                ..Default::default()
            },
            |ui| {
                outcome = picker.overlay(ui, bounds, Language::English);
            },
        );
        output.textures_delta.clear();
        outcome
    };
    let button = |pos, pressed| Event::PointerButton {
        pos,
        button: PointerButton::Primary,
        pressed,
        modifiers: Default::default(),
    };
    frame(vec![]);
    let start = pos2(800., 500.);
    frame(vec![Event::PointerMoved(start), button(start, true)]);
    frame(vec![Event::PointerMoved(pos2(230., 210.))]);
    assert!(matches!(
        frame(vec![button(pos2(200., 200.), false)]),
        Outcome::Selecting
    ));
    frame(vec![]);
    let bar = ctx.memory(|m| m.area_rect("canvas-actions").unwrap());
    assert!(
        bar.top() > 500. && (bar.center().x - 500.).abs() < 2.,
        "{bar:?}"
    );
    let confirm = bar.center();
    frame(vec![Event::PointerMoved(confirm), button(confirm, true)]);
    assert!(matches!(
        frame(vec![button(confirm, false)]),
        Outcome::Apply([200, 200, 600, 300])
    ));

    let end = pos2(990., 795.);
    frame(vec![Event::PointerMoved(start), button(start, true)]);
    frame(vec![Event::PointerMoved(end)]);
    frame(vec![button(end, false)]);
    frame(vec![]);
    let bar = ctx.memory(|m| m.area_rect("canvas-actions").unwrap());
    assert!(bounds.contains_rect(bar), "{bar:?}");
    let cancel = bar.right_center() - vec2(32., 0.);
    frame(vec![Event::PointerMoved(cancel), button(cancel, true)]);
    assert!(matches!(
        frame(vec![button(cancel, false)]),
        Outcome::Cancel
    ));
}
