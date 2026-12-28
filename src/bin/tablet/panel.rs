use super::*;
use egui::{vec2, Color32, RichText, Stroke};
const ACCENT: Color32 = Color32::from_rgb(73, 202, 176);
const KEY: &str = "tablet.profiles.v1";

#[path = "language.rs"]
mod language;
use language::Language;

pub struct Panel {
    language: Language,
    locale: String,
    shared: Shared,
    screens: Vec<Screen>,
    profiles: Profiles,
    active: String,
    edited: String,
    last_poll: Instant,
    last_displays: Instant,
    tab: usize,
    pan: Option<(egui::Pos2, tablet_link::View)>,
    backup: String,
    notice: String,
    pick: Option<(Instant, Option<[i32; 2]>)>,
}
impl Panel {
    pub fn new(shared: Shared, screens: Vec<Screen>, cc: &eframe::CreationContext<'_>) -> Self {
        let profiles: Profiles = cc
            .storage
            .and_then(|s| eframe::get_value(s, KEY))
            .unwrap_or_default();
        if let Some(mode) = cc.storage.and_then(|s| s.get_string("test-mode")) {
            shared.lock().unwrap().settings.test =
                mode == "true" || std::env::args().any(|a| a == "--test-pad");
        }
        {
            let mut initial = shared.lock().unwrap();
            initial.settings.profile = profiles.global;
            initial.settings.screen = profiles.global.screen(&screens);
        }
        let mut style = (*cc.egui_ctx.global_style()).clone();
        style.visuals = egui::Visuals::dark();
        style.visuals.panel_fill = Color32::from_rgb(25, 29, 35);
        style.visuals.selection.bg_fill = Color32::from_rgb(28, 101, 96);
        style.spacing.item_spacing = vec2(8., 10.);
        style.spacing.button_padding = vec2(9., 6.);
        style.spacing.slider_width = 124.;
        cc.egui_ctx.set_global_style(style);
        Self {
            locale: sys_locale::get_locale().unwrap_or_default(),
            language: Language::from_saved(
                cc.storage.and_then(|s| s.get_string("language")).as_deref(),
            ),
            shared,
            screens,
            profiles,
            active: String::new(),
            edited: String::new(),
            last_poll: Instant::now(),
            last_displays: Instant::now(),
            tab: 0,
            pan: None,
            backup: "tablet".into(),
            notice: String::new(),
            pick: None,
        }
    }
    fn controls(&mut self, ui: &mut egui::Ui, turn: u8, raw: f32) {
        let lang = self.language.resolve(&self.locale);
        let tr = |s: &'static str| lang.text(s);
        ui.collapsing(tr("Backup & restore"), |ui| {
            let dir = key_path().with_file_name("profiles");
            ui.small(dir.display().to_string());
            ui.text_edit_singleline(&mut self.backup);
            let name = self.backup.trim();
            if name.is_empty()
                || !name
                    .chars()
                    .all(|c| c.is_alphanumeric() || matches!(c, '-' | '_'))
            {
                ui.label(tr("Use letters, numbers, hyphens or underscores."));
                return;
            }
            let file = dir.join(format!("{name}.ron"));
            ui.horizontal(|ui| {
                if ui.button(tr("Export")).clicked() {
                    let result = (|| -> io::Result<()> {
                        let text = ron::to_string(&self.profiles).map_err(io::Error::other)?;
                        fs::create_dir_all(&dir)?;
                        fs::File::create_new(&file)?.write_all(text.as_bytes())
                    })();
                    self.notice = result.map_or_else(|e| e.to_string(), |_| "Backup saved".into());
                }
                if ui.button(tr("Import & restore")).clicked() {
                    match fs::read_to_string(&file)
                        .map_err(|e| e.to_string())
                        .and_then(|s| Profiles::from_backup(&s))
                    {
                        Ok(p) => {
                            self.profiles = p;
                            self.edited.clear();
                            self.active.clear();
                            self.pick = None;
                            self.notice = "Backup restored".into();
                        }
                        Err(e) => self.notice = e,
                    }
                }
            });
            ui.small(lang.text(&self.notice));
        });
        ui.label(RichText::new(tr("Application profile")).weak());
        egui::ComboBox::from_id_salt("apps")
            .width(ui.available_width())
            .selected_text(if self.edited.is_empty() {
                tr("Global defaults")
            } else {
                &self.edited
            })
            .show_ui(ui, |ui| {
                ui.selectable_value(&mut self.edited, String::new(), tr("Global defaults"));
                for name in self.profiles.apps.keys() {
                    ui.selectable_value(&mut self.edited, name.clone(), name);
                }
            });
        if !self.active.is_empty() && !self.profiles.apps.contains_key(&self.active) {
            if ui
                .button(format!("+  {} {}", tr("Add profile for"), self.active))
                .clicked()
            {
                self.edited = self.active.clone();
                self.profiles
                    .apps
                    .insert(self.edited.clone(), self.profiles.global);
            }
        }
        if !self.edited.is_empty() && ui.small_button(tr("Remove profile")).clicked() {
            self.profiles.apps.remove(&self.edited);
            self.profiles.keys.remove(&self.edited);
            self.edited.clear();
        }
        ui.separator();
        ui.horizontal(|ui| {
            ui.selectable_value(&mut self.tab, 0, tr("Mapping"));
            ui.selectable_value(&mut self.tab, 1, tr("Pen & buttons"));
            ui.selectable_value(&mut self.tab, 2, tr("Shortcuts"));
        });
        if self.tab == 2 {
            ui.label(tr(
                "Mod is Command on Mac and Ctrl on Windows. Leave a field blank to disable it.",
            ));
            let inherited = self
                .profiles
                .keys
                .get("")
                .cloned()
                .unwrap_or_else(|| DEFAULT_KEYS.map(str::to_string));
            let mut keys = self
                .profiles
                .keys
                .get(&self.edited)
                .cloned()
                .unwrap_or(inherited);
            let mut changed = false;
            for (name, key) in actions::KEY_NAMES.iter().zip(&mut keys) {
                ui.horizontal(|ui| {
                    ui.add_sized([85., 24.], egui::Label::new(tr(name)));
                    changed |= ui
                        .add(egui::TextEdit::singleline(key).desired_width(140.))
                        .changed();
                    if !key.is_empty() && Chord::parse(key).is_none() {
                        ui.colored_label(Color32::LIGHT_RED, "!");
                    }
                });
            }
            if changed {
                self.profiles.keys.insert(self.edited.clone(), keys);
            }
            if ui.button(tr("Reset shortcuts")).clicked() {
                self.profiles.keys.remove(&self.edited);
            }
            ui.small(tr(
                "Combine Mod, Shift, Alt or Ctrl with a letter, digit, [ ] - =, Space, Tab or Esc.",
            ));
            return;
        }
        let p = self
            .profiles
            .apps
            .get_mut(&self.edited)
            .unwrap_or(&mut self.profiles.global);
        if self.tab == 0 {
            ui.label(tr("Display"));
            let monitor = p.monitor(&self.screens);
            let name = |r: Screen| {
                let [x, y, w, h] = r;
                let location = if x == 0 && y == 0 {
                    tr("Main")
                } else if x < 0 {
                    tr("Left")
                } else if x > 0 {
                    tr("Right")
                } else if y < 0 {
                    tr("Above")
                } else {
                    tr("Below")
                };
                format!("{location}   {w} × {h}")
            };
            egui::ComboBox::from_id_salt("screen")
                .width(ui.available_width())
                .selected_text(if p.desktop {
                    tr("All displays").into()
                } else {
                    name(monitor)
                })
                .show_ui(ui, |ui| {
                    for &r in &self.screens {
                        let id = if r[..2] == [0, 0] {
                            None
                        } else {
                            Some([r[0], r[1]])
                        };
                        if ui
                            .selectable_label(!p.desktop && p.display == id, name(r))
                            .clicked()
                        {
                            p.desktop = false;
                            p.display = id;
                            p.crop = None;
                            self.pick = None;
                        }
                    }
                    if ui.selectable_label(p.desktop, tr("All displays")).clicked() {
                        p.desktop = true;
                        p.crop = None;
                        self.pick = None;
                    }
                });
            if !p.desktop {
                if let Some((at, first)) = self.pick {
                    let left = 3. - at.elapsed().as_secs_f32();
                    ui.label(format!(
                        "{} {} · {:.1} s",
                        tr("Point to the"),
                        if first.is_some() {
                            tr("bottom right")
                        } else {
                            tr("top left")
                        },
                        left.max(0.)
                    ));
                    if ui.button(tr("Cancel")).clicked() {
                        self.pick = None;
                    } else if left <= 0. {
                        self.pick = None;
                        if let Some([a, b]) = platform::cursor() {
                            let x = (a - monitor[0]).clamp(0, monitor[2] - 1);
                            let y = (b - monitor[1]).clamp(0, monitor[3] - 1);
                            if let Some([u, v]) = first {
                                if (u - x).abs() >= 30 && (v - y).abs() >= 30 {
                                    p.crop = Some([
                                        x.min(u),
                                        y.min(v),
                                        (u - x).abs() + 1,
                                        (v - y).abs() + 1,
                                    ]);
                                }
                            } else {
                                self.pick = Some((Instant::now(), Some([x, y])));
                            }
                        }
                    }
                } else {
                    ui.horizontal(|ui| {
                        if ui.button(tr("Pick corners")).clicked() {
                            self.pick = Some((Instant::now(), None));
                        }
                        if ui.button(tr("Full display")).clicked() {
                            p.crop = None;
                        }
                    });
                    if let Some(r) = &mut p.crop {
                        ui.horizontal(|ui| {
                            ui.label(tr("Left / Top"));
                            for i in 0..2 {
                                ui.add(
                                    egui::DragValue::new(&mut r[i]).range(0..=monitor[i + 2] - 30),
                                );
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.label(tr("Width / Height"));
                            for i in 0..2 {
                                let limit = monitor[i + 2] - r[i];
                                ui.add(egui::DragValue::new(&mut r[i + 2]).range(30..=limit));
                            }
                        });
                    }
                }
            }
            let screen = p.screen(&self.screens);
            ui.horizontal(|ui| {
                ui.label(tr("Rotation"));
                egui::ComboBox::from_id_salt("turn")
                    .selected_text(p.rotation.map_or(tr("Follow Kindle").into(), |t| {
                        format!("{}°", t as u16 * 90)
                    }))
                    .show_ui(ui, |ui| {
                        ui.selectable_value(&mut p.rotation, None, tr("Follow Kindle"));
                        for t in 0..4 {
                            ui.selectable_value(
                                &mut p.rotation,
                                Some(t),
                                format!("{}°", t as u16 * 90),
                            );
                        }
                    });
            });
            ui.checkbox(&mut p.proportional, tr("Keep aspect ratio"));
            let s = Settings {
                profile: *p,
                screen,
                test: true,
            };
            let t = p.rotation.unwrap_or(turn);
            let [x, y, w, h] = s.area(t, turn);
            let size = if t % 2 == 1 {
                vec2(152., 114.)
            } else {
                vec2(90., 120.)
            };
            let (zone, _) =
                ui.allocate_exact_size(vec2(ui.available_width(), size.y), egui::Sense::hover());
            let outer = egui::Rect::from_center_size(zone.center(), size);
            ui.painter().rect_filled(outer, 6., Color32::from_gray(68));
            let region = egui::Rect::from_min_size(
                outer.min + vec2(x * size.x, y * size.y),
                vec2(w * size.x, h * size.y),
            );
            ui.painter().rect_filled(region, 2., ACCENT);
            slider(ui, tr("Area size"), &mut p.size, 0.2..=1.);
            slider(ui, tr("Horizontal"), &mut p.offset[0], 0.0..=1.);
            slider(ui, tr("Vertical"), &mut p.offset[1], 0.0..=1.);
        } else {
            ui.horizontal(|ui| {
                for (value, label) in [(0.65, tr("Soft")), (1., tr("Standard")), (1.6, tr("Firm"))]
                {
                    ui.selectable_value(&mut p.gamma, value, label);
                }
            });
            let (r, _) =
                ui.allocate_exact_size(vec2(ui.available_width(), 105.), egui::Sense::hover());
            ui.painter().rect_filled(r, 5., Color32::from_gray(15));
            let plot = |x: f32| r.shrink(5.).lerp_inside(vec2(x, 1. - p.response(x)));
            ui.painter().line_segment(
                [r.shrink(5.).left_bottom(), r.shrink(5.).right_top()],
                Stroke::new(1., Color32::from_gray(88)),
            );
            ui.painter().add(egui::Shape::line(
                (0..=100).map(|i| plot(i as f32 / 100.)).collect(),
                Stroke::new(2., ACCENT),
            ));
            ui.painter().circle_filled(plot(raw), 4., Color32::WHITE);
            slider(ui, tr("Gamma"), &mut p.gamma, 0.3..=3.);
            slider(ui, tr("Threshold"), &mut p.threshold, 0.0..=0.4);
            slider(ui, tr("Max pressure"), &mut p.full, 0.5..=1.);
            slider(ui, tr("Eraser curve"), &mut p.eraser_gamma, 0.3..=3.);
            ui.checkbox(&mut p.tip_assist, tr("Tip-up assist (3 px)"));
            ui.label(tr("Hold the pen button"));
            ui.horizontal(|ui| {
                ui.selectable_value(&mut p.side, Side::Barrel, tr("Native"));
                ui.selectable_value(&mut p.side, Side::Erase, tr("Eraser"));
                ui.selectable_value(&mut p.side, Side::Off, tr("Off"));
            });
            ui.horizontal(|ui| {
                ui.selectable_value(&mut p.side, Side::Precision, tr("Precision ¼"));
                ui.selectable_value(&mut p.side, Side::Hold, tr("Pressure hold"));
            });
        }
        if ui.small_button(tr("Reset profile")).clicked() {
            *p = Profile::DEFAULT;
        }
    }
}

fn slider(ui: &mut egui::Ui, label: &str, value: &mut f32, range: std::ops::RangeInclusive<f32>) {
    ui.horizontal(|ui| {
        ui.label(label);
        ui.add(egui::Slider::new(value, range).fixed_decimals(2));
    });
}
impl eframe::App for Panel {
    fn save(&mut self, storage: &mut dyn eframe::Storage) {
        storage.set_string("language", self.language.code().into());
        eframe::set_value(storage, KEY, &self.profiles);
        storage.set_string(
            "test-mode",
            self.shared.lock().unwrap().settings.test.to_string(),
        );
    }
    fn auto_save_interval(&self) -> Duration {
        Duration::from_secs(3)
    }
    fn logic(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        ctx.request_repaint_after(Duration::from_millis(200));
        if self.last_displays.elapsed() > Duration::from_secs(2) {
            let screens = platform::displays();
            if !screens.is_empty() {
                self.screens = screens;
            }
            self.last_displays = Instant::now();
        }
        if self.last_poll.elapsed() > Duration::from_millis(180) {
            self.last_poll = Instant::now();
            if self.pick.is_none() && !ctx.input(|i| i.focused) {
                if let Some(app) = platform::foreground() {
                    if app != self.active
                        && !matches!(
                            app.as_str(),
                            "org.kindletablet.desktop" | "kindle tablet.exe" | "kindle-tablet.exe"
                        )
                    {
                        self.active = app;
                        self.edited = if self.profiles.apps.contains_key(&self.active) {
                            self.active.clone()
                        } else {
                            String::new()
                        };
                    }
                }
            }
        }
        let mut d = self.shared.lock().unwrap();
        if !d.pen.touch {
            let profile = self
                .profiles
                .apps
                .get_mut(&self.edited)
                .unwrap_or(&mut self.profiles.global);
            if d.next_display {
                let current = profile.monitor(&self.screens);
                profile.desktop = false;
                profile.crop = None;
                let idx = self.screens.iter().position(|v| *v == current).unwrap_or(0);
                let [x, y, _, _] = self.screens[(idx + 1) % self.screens.len()];
                profile.display = if (x, y) == (0, 0) { None } else { Some([x, y]) };
                d.next_display = false;
            }
            let profile = *profile;
            d.keys = if let Some(keys) = self
                .profiles
                .keys
                .get(&self.edited)
                .or_else(|| self.profiles.keys.get(""))
            {
                std::array::from_fn(|i| Chord::parse(&keys[i]))
            } else {
                DEFAULT_KEYS.map(Chord::parse)
            };
            d.settings.profile = profile;
            d.settings.screen = profile.screen(&self.screens);
        }
    }
    fn ui(&mut self, ui: &mut egui::Ui, _: &mut eframe::Frame) {
        let lang = self.language.resolve(&self.locale);
        let tr = |s: &'static str| lang.text(s);
        let (turn, raw, status) = {
            let s = self.shared.lock().unwrap();
            (s.turn, s.raw, s.status.clone())
        };
        egui::CentralPanel::default().show(ui, |ui| {
            ui.add_space(6.);
            ui.horizontal(|ui| {
                ui.heading("Kindle Scribe 3");
                ui.colored_label(
                    if status.ends_with("connected") {
                        ACCENT
                    } else {
                        Color32::LIGHT_GRAY
                    },
                    lang.text(&status),
                );
                #[cfg(target_os = "macos")]
                if !platform::has_post_event_access() && ui.button(tr("Allow Accessibility")).clicked() {
                    let _ = platform::open_accessibility_settings();
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    egui::ComboBox::from_id_salt("language")
                        .selected_text(self.language.name(lang))
                        .show_ui(ui, |ui| {
                            for option in [Language::System, Language::English, Language::Chinese] {
                                ui.selectable_value(&mut self.language, option, option.name(lang));
                            }
                        });
                });
            });
            ui.separator();
            ui.horizontal_top(|ui| {
                ui.allocate_ui_with_layout(
                    vec2(289., ui.available_height()),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        egui::ScrollArea::vertical().show(ui, |ui| {
                            ui.set_width(276.);
                            self.controls(ui, turn, raw);
                        });
                    },
                );
                ui.separator();
                ui.vertical(|ui| {
                    let mut d = self.shared.lock().unwrap();
                    ui.horizontal(|ui| {
                        if ui
                            .selectable_value(&mut d.settings.test, true, tr("Test pad"))
                            .changed()
                        {
                            d.strokes.clear();
                            d.preview.redo.clear();
                        }
                        if ui
                            .selectable_value(&mut d.settings.test, false, tr("Control computer"))
                            .changed()
                        {
                            d.strokes.clear();
                            d.preview.redo.clear();
                        }
                        if ui.button(tr("Clear pad")).clicked() {
                            d.strokes.clear();
                            d.preview.redo.clear();
                        }
                    });
                    let pen = d.pen;
                    ui.small(format!(
                        "{} {:.0} Hz    ·    {} {}", tr("Report rate"), d.stats.hz, tr("Dropped frames"), d.stats.lost
                    ));
                    ui.label(format!(
                        "{}    {}  {:.0} / 4095    {}  {:.0}°   {:.0}°    {}  {}°",
                        if pen.eraser {
                            tr("Eraser")
                        } else if pen.stylus1 || pen.stylus2 {
                            tr("Side button")
                        } else if pen.touch {
                            tr("Drawing")
                        } else if pen.tool_pen {
                            tr("Hovering")
                        } else {
                            tr("Idle")
                        },
                        tr("Pressure"), d.raw * 4095., tr("Tilt"),
                        pen.tilt_x as f32 / 100.,
                        pen.tilt_y as f32 / 100.,
                        tr("Rotation"), d.settings.profile.rotation.unwrap_or(turn) as u16 * 90
                    ));
                    ui.add(
                        egui::ProgressBar::new(d.pressure)
                            .fill(ACCENT)
                            .show_percentage(),
                    );
                    if !d.settings.test {
                        self.pan = None;
                        ui.label(tr("Pen input is active. Switch to your drawing app to start drawing."));
                        #[cfg(target_os = "macos")]
                        if !platform::has_post_event_access() {
                            ui.colored_label(
                                Color32::LIGHT_RED,
                                tr("Allow Kindle Tablet in System Settings → Privacy & Security → Accessibility."),
                            );
                        }
                    } else {
                        let before = actions::preview_view(d.preview.view, d.settings, d.turn);
                        let mut viewport = before;
                        ui.horizontal(|ui| {
                            let center = [0.5, 0.5];
                            if ui.button("−").clicked() {
                                viewport = viewport.moved(center, center, 1. / 1.2);
                            }
                            ui.label(
                                RichText::new(format!("{:.0}%", viewport.scale * 100.))
                                    .size(20.)
                                    .color(ACCENT)
                                    .strong(),
                            );
                            if ui.button("+").clicked() {
                                viewport = viewport.moved(center, center, 1.2);
                            }
                            if ui.button(tr("Reset")).clicked() {
                                viewport = tablet_link::View::default();
                            }
                            ui.small(format!(
                                "{} · {} · {} {:+}", tr("Drag to pan"),
                                if d.preview.erase { tr("Eraser") } else { tr("Brush") },
                                tr("Brush size"), d.preview.brush
                            ));
                        });
                        let aspect = d.settings.aspect();
                        let width = ui
                            .available_width()
                            .min(ui.available_height() * aspect)
                            .max(1.);
                        let (rect, response) = ui
                            .allocate_exact_size(vec2(width, width / aspect), egui::Sense::drag());
                        if before != viewport {
                            d.preview.moved = true;
                        }
                        ui.input(|input| {
                            for event in &input.events {
                                d.preview.moved |=
                                    update_pan(event, rect, &mut self.pan, &mut viewport);
                            }
                        });
                        if response.hovered() || self.pan.is_some() {
                            ui.ctx().set_cursor_icon(if self.pan.is_some() {
                                egui::CursorIcon::Grabbing
                            } else {
                                egui::CursorIcon::Grab
                            });
                        }
                        if viewport != before {
                            d.preview.view = actions::physical_view(viewport, d.settings, d.turn);
                        }
                        let t = d.settings.profile.rotation.unwrap_or(d.turn);
                        let [left, top, aw, ah] = d.settings.area(t, d.turn);
                        let panel = if t % 2 == 0 {
                            vec2(1986., 2648.)
                        } else {
                            vec2(2648., 1986.)
                        };
                        let unit = rect.size() / (panel * vec2(aw, ah));
                        let view = d.preview.view;
                        let zoom = view.scale;
                        let strokes = d.strokes.clone();
                        let show_eraser = pen.eraser || d.preview.erase;
                        drop(d);
                        let paper = Color32::from_rgb(248, 248, 244);
                        let painter = ui.painter().with_clip_rect(rect);
                        painter.rect_filled(rect, 4., paper);
                        let pos = |p: PenState| {
                            let [u, v] = actions::project(p, view, t);
                            rect.lerp_inside(vec2((u - left) / aw, (v - top) / ah))
                        };
                        let mut last = PenState::default();
                        for point in strokes {
                            if point.touch {
                                let end = pos(point);
                                let start = if last.touch && last.eraser == point.eraser {
                                    pos(last)
                                } else {
                                    end
                                };
                                let k = zoom / point.drawn_scale;
                                let diameter = if point.eraser {
                                    64.
                                } else {
                                    (3. + (point.pressure / 380) as f32)
                                        * 1.25f32.powi(point.width_step as i32)
                                };
                                let radius = unit * ((diameter * k).round().max(1.) * 0.5);
                                let (radius, color) = if point.eraser {
                                    // Cover the antialiased edge of the previous ink as well.
                                    (
                                        radius + egui::Vec2::splat(1. / ui.pixels_per_point()),
                                        paper,
                                    )
                                } else {
                                    (radius, Color32::from_rgb(25, 41, 58))
                                };
                                preview_segment(&painter, start, end, radius, color);
                            }
                            last = point;
                        }
                        if pen.in_range() {
                            let center = rect
                                .lerp_inside(vec2(pen.x as f32 / 65535., pen.y as f32 / 65535.));
                            let radius = if show_eraser {
                                unit * 32.
                            } else {
                                egui::Vec2::splat(4.)
                            };
                            painter.add(egui::Shape::ellipse_stroke(
                                center,
                                radius,
                                Stroke::new(1.5, Color32::from_rgb(36, 148, 136)),
                            ));
                        }
                    }
                });
            });
        });
    }
}

// Use press/release positions even when a short drag fits in a single frame.
fn update_pan(
    event: &egui::Event,
    rect: egui::Rect,
    pan: &mut Option<(egui::Pos2, tablet_link::View)>,
    view: &mut tablet_link::View,
) -> bool {
    use egui::{Event, PointerButton::Primary};
    match *event {
        Event::PointerButton {
            pos,
            button: Primary,
            pressed: true,
            ..
        } if rect.contains(pos) => *pan = Some((pos, *view)),
        Event::PointerMoved(pos)
        | Event::PointerButton {
            pos,
            button: Primary,
            pressed: false,
            ..
        } => {
            if let Some((origin, initial)) = *pan {
                let delta = pos - origin;
                view.x = initial.x + delta.x / rect.width();
                view.y = initial.y + delta.y / rect.height();
                if matches!(event, Event::PointerButton { .. }) {
                    *pan = None;
                    return *view != initial;
                }
            }
        }
        Event::WindowFocused(false) | Event::PointerGone => {
            if pan.take().is_some() {
                return true;
            }
        }
        _ => (),
    }
    false
}
#[test]
fn short_drag_commits_once_even_in_one_frame() {
    let rect = egui::Rect::from_min_size(egui::pos2(5., 5.), vec2(400., 200.));
    let mut origin = None;
    let mut preview = Preview::default();
    for (pressed, x, y) in [(true, 100., 100.), (false, 180., 50.)] {
        preview.moved |= update_pan(
            &egui::Event::PointerButton {
                pos: egui::pos2(x, y),
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            },
            rect,
            &mut origin,
            &mut preview.view,
        );
    }
    assert!(preview.moved && origin.is_none());
    assert_eq!((preview.view.x, preview.view.y), (0.2, -0.25));
}

// A circular nib becomes an ellipse when the two mapping axes have different scales.
fn preview_segment(
    painter: &egui::Painter,
    start: egui::Pos2,
    end: egui::Pos2,
    radius: egui::Vec2,
    color: Color32,
) {
    if (radius.x - radius.y).abs() < 0.001 {
        painter.line_segment([start, end], Stroke::new(radius.x * 2., color));
        painter.circle_filled(end, radius.x, color);
    } else {
        if start != end {
            let n = ((end - start) / radius).normalized().rot90() * radius;
            painter.add(egui::Shape::convex_polygon(
                vec![start + n, end + n, end - n, start - n],
                color,
                Stroke::NONE,
            ));
        }
        painter.add(egui::Shape::ellipse_filled(end, radius, color));
    }
}
