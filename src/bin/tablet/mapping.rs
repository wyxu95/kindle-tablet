use super::*;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

pub type Screen = [i32; 4];

#[derive(Default, Serialize, Deserialize)]
pub struct Profiles {
    pub global: Profile,
    pub apps: BTreeMap<String, Profile>,
    #[serde(default)]
    pub keys: BTreeMap<String, [String; 9]>,
}
#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Profile {
    pub display: Option<[i32; 2]>,
    pub crop: Option<Screen>,
    pub desktop: bool,
    pub rotation: Option<u8>,
    pub gamma: f32,
    pub eraser_gamma: f32,
    pub tip_assist: bool,
    pub threshold: f32,
    pub full: f32,
    pub side: Side,
    pub size: f32,
    pub offset: [f32; 2],
    pub proportional: bool,
}
#[derive(Clone, Copy, PartialEq, Serialize, Deserialize)]
pub enum Side {
    Precision,
    Hold,
    Barrel,
    Erase,
    Off,
}
impl Profile {
    pub const DEFAULT: Self = Self {
        display: None,
        crop: None,
        desktop: false,
        rotation: None,
        gamma: 1.,
        eraser_gamma: 1.,
        tip_assist: false,
        threshold: 0.,
        full: 1.,
        side: Side::Barrel,
        size: 1.,
        offset: [0.5, 0.5],
        proportional: true,
    };
    pub fn response(self, p: f32) -> f32 {
        ((p - self.threshold) / (self.full - self.threshold))
            .clamp(0., 1.)
            .powf(self.gamma)
    }
    pub fn monitor(self, screens: &[Screen]) -> Screen {
        screens
            .iter()
            .copied()
            .find(|r| Some([r[0], r[1]]) == self.display)
            .unwrap_or(screens[0])
    }
    pub fn screen(self, screens: &[Screen]) -> Screen {
        if self.desktop {
            let x = screens.iter().map(|r| r[0]).min().unwrap();
            let y = screens.iter().map(|r| r[1]).min().unwrap();
            let right = screens.iter().map(|r| r[0] + r[2]).max().unwrap();
            let bottom = screens.iter().map(|r| r[1] + r[3]).max().unwrap();
            return [x, y, right - x, bottom - y];
        }
        let m = self.monitor(screens);
        if let Some([x, y, w, h]) = self.crop {
            if x >= 0
                && y >= 0
                && w > 0
                && h > 0
                && x + w <= m[2]
                && y + h <= m[3]
                && self.display.unwrap_or([0, 0]) == [m[0], m[1]]
            {
                return [m[0] + x, m[1] + y, w, h];
            }
        }
        m
    }
}
impl Default for Profile {
    fn default() -> Self {
        Self::DEFAULT
    }
}

#[derive(Clone, Copy)]
pub struct Settings {
    pub profile: Profile,
    pub screen: Screen,
    pub test: bool,
}
impl Settings {
    pub fn aspect(self) -> f32 {
        self.screen[2] as f32 / self.screen[3] as f32
    }
    pub fn area(self, turn: u8, physical: u8) -> [f32; 4] {
        let (w, h) = if turn % 2 == 0 {
            (1986., 2648.)
        } else {
            (2648., 1986.)
        };
        let (mut x, mut y, mut a, mut b) = (0., 0., w, h);
        // Keep the 140 px toolbar and eraser clearance out of the active area.
        match (turn + 4 - physical) % 4 {
            0 => {
                y = 160.;
                b -= 160.;
            }
            1 => a -= 160.,
            2 => b -= 160.,
            _ => {
                x = 160.;
                a -= 160.;
            }
        }
        let p = self.profile;
        let mut width = a * p.size;
        let mut height = b * p.size;
        if p.proportional {
            width = width.min(height * self.aspect());
            height = width / self.aspect();
        }
        [
            (x + (a - width) * p.offset[0]) / w,
            (y + (b - height) * p.offset[1]) / h,
            width / w,
            height / h,
        ]
    }
}
pub fn orientation(report: Report) -> u8 {
    if report[11] & 4 != 0 {
        report[11] & 3
    } else {
        1
    }
}
pub fn mapped(report: Report, s: Settings) -> PenState {
    let v = |i: usize| i16::from_le_bytes([report[2 * i], report[2 * i + 1]]) as i32;
    let (x, y) = (v(0) as f32 / 16782., v(1) as f32 / 22376.);
    let p = s.profile;
    let physical = orientation(report);
    let turn = p.rotation.unwrap_or(physical);
    let (u, vpos, tx, ty) = match turn {
        1 => (1. - y, x, -v(4), v(3)),
        2 => (1. - x, 1. - y, -v(3), -v(4)),
        3 => (y, 1. - x, v(4), -v(3)),
        _ => (x, y, v(3), v(4)),
    };
    let [left, top, width, height] = s.area(turn, physical);
    let (u, vpos) = ((u - left) / width, (vpos - top) / height);
    let active = (0.0..=1.0).contains(&u) && (0.0..=1.0).contains(&vpos);
    let flags = v(5);
    let raw = v(2) as f32 / 4095.;
    let eraser = flags & 4 != 0 || (flags & 2 != 0 && flags & 8 != 0 && p.side == Side::Erase);
    // A stroke just outside the active rectangle can still erase pixels inside it.
    // Clip the preview when painting, and keep OS pointers inside the mapped area.
    let outside_eraser = s.test && eraser;
    let touch = (active || outside_eraser) && flags & 1 != 0 && (eraser || raw >= p.threshold);
    let coord =
        |n: f32| ((if outside_eraser { n } else { n.clamp(0., 1.) }) * 65535.).round() as i32;
    PenState {
        x: coord(u),
        y: coord(vpos),
        pressure: if touch {
            let pressure = if eraser {
                raw.clamp(0., 1.).powf(p.eraser_gamma)
            } else {
                p.response(raw)
            };
            (pressure * 4095.).round() as i32
        } else {
            0
        },
        tilt_x: tx,
        tilt_y: ty,
        touch,
        eraser,
        tool_pen: flags & 2 != 0 && !eraser,
        stylus1: flags & 8 != 0 && p.side == Side::Barrel,
        stylus2: flags & 16 != 0,
        width_step: 0,
        drawn_scale: 1.,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn four_rotations_keep_tilt_and_position_in_sync() {
        let mut r = [0u8; 16];
        r[0..2].copy_from_slice(&6000i16.to_le_bytes());
        r[2..4].copy_from_slice(&8000i16.to_le_bytes());
        r[6..8].copy_from_slice(&2000i16.to_le_bytes());
        r[8..10].copy_from_slice(&(-1000i16).to_le_bytes());
        r[10] = 3;
        let s = Settings {
            screen: [-1512, -9, 1512, 982],
            profile: Profile {
                proportional: false,
                ..Default::default()
            },
            test: true,
        };
        for (i, (right, bottom, tx, ty)) in [
            (false, false, 2000, -1000),
            (true, false, 1000, 2000),
            (true, true, -2000, 1000),
            (false, true, -1000, -2000),
        ]
        .into_iter()
        .enumerate()
        {
            r[11] = 4 + i as u8;
            let p = mapped(r, s);
            assert_eq!(
                (p.x > 32767, p.y > 32767, p.tilt_x, p.tilt_y),
                (right, bottom, tx, ty)
            );
            assert!(p.touch);
        }
    }
    #[test]
    fn pressure_threshold_and_side_eraser() {
        let s = Settings {
            screen: [0, 0, 1920, 1200],
            profile: Profile {
                threshold: 0.1,
                full: 0.8,
                side: Side::Erase,
                ..Default::default()
            },
            test: true,
        };
        let mut r = [0; 16];
        r[0..2].copy_from_slice(&8391i16.to_le_bytes());
        r[2..4].copy_from_slice(&11188i16.to_le_bytes());
        r[10] = 3;
        assert!(!mapped(r, s).touch);
        r[4..6].copy_from_slice(&3500i16.to_le_bytes());
        assert_eq!(mapped(r, s).pressure, 4095);
        r[10] = 11;
        let pen = mapped(r, s);
        assert!(pen.eraser && pen.touch && !pen.stylus1);
    }
    #[test]
    fn crop_and_desktop_support_negative_origins() {
        let screens = [
            [0, 0, 1920, 1200],
            [-1512, -9, 1512, 982],
            [1920, -180, 1200, 1920],
        ];
        let mut p = Profile {
            display: Some([-1512, -9]),
            crop: Some([10, 20, 600, 860]),
            ..Default::default()
        };
        assert_eq!(p.screen(&screens), [-1502, 11, 600, 860]);
        assert_eq!(p.screen(&screens[..1]), screens[0]);
        p.desktop = true;
        assert_eq!(p.screen(&screens), [-1512, -180, 4632, 1920]);
    }
    #[test]
    fn unavailable_display_falls_back_to_main() {
        let screens = [
            [0, 0, 1920, 1200],
            [-1512, -9, 1512, 982],
            [1920, -180, 1200, 1920],
        ];
        for screen in screens {
            let p = Profile {
                display: Some([screen[0], screen[1]]),
                ..Default::default()
            };
            assert_eq!(p.screen(&screens), screen);
            assert_eq!(p.screen(&screens[..1]), screens[0]);
            let s = Settings {
                screen,
                profile: p,
                test: true,
            };
            for t in 0..4 {
                let [x, y, w, h] = s.area(t, t);
                let ratio = if t % 2 == 0 { 0.75 } else { 4. / 3. };
                assert!((w / h * ratio - s.aspect()).abs() < 0.0001);
                assert!(x >= 0. && y >= 0. && x + w <= 1.0001 && y + h <= 1.0001);
            }
        }
    }
}

#[derive(Default)]
pub struct Assist {
    anchor: Option<(i32, i32)>,
    hold: Option<i32>,
}
impl Assist {
    pub fn process(
        &mut self,
        current: &mut PenState,
        previous: PenState,
        settings: Settings,
        button: bool,
    ) {
        let p = settings.profile;
        if button && p.side == Side::Precision && current.in_range() {
            let (x, y) = *self.anchor.get_or_insert((current.x, current.y));
            current.x = x + (current.x - x) / 4;
            current.y = y + (current.y - y) / 4;
        } else {
            self.anchor = None;
        }
        if button && p.side == Side::Hold && current.touch && !current.eraser {
            current.pressure = *self.hold.get_or_insert(current.pressure);
        } else {
            self.hold = None;
        }
        if p.tip_assist && previous.touch && !current.touch {
            let dx = (current.x - previous.x) as f32 * settings.screen[2] as f32 / 65535.;
            let dy = (current.y - previous.y) as f32 * settings.screen[3] as f32 / 65535.;
            if dx.hypot(dy) <= 3. {
                current.x = previous.x;
                current.y = previous.y;
            }
        }
    }
}
#[test]
fn pressure_hold_and_precision_release() {
    let mut helper = Assist::default();
    let mut s = Settings {
        profile: Profile {
            side: Side::Hold,
            ..Default::default()
        },
        screen: [0, 0, 1920, 1200],
        test: true,
    };
    let mut p = PenState {
        touch: true,
        pressure: 800,
        tool_pen: true,
        x: 1000,
        ..Default::default()
    };
    helper.process(&mut p, PenState::default(), s, true);
    p.pressure = 1200;
    helper.process(&mut p, PenState::default(), s, true);
    assert_eq!(p.pressure, 800);
    s.profile.side = Side::Precision;
    helper.process(&mut p, PenState::default(), s, true);
    p.x = 1400;
    helper.process(&mut p, PenState::default(), s, true);
    assert_eq!(p.x, 1100);
    p.x = 1500;
    helper.process(&mut p, PenState::default(), s, false);
    assert_eq!(p.x, 1500);
}

impl Profiles {
    pub fn from_backup(text: &str) -> Result<Self, String> {
        let profiles: Self = ron::from_str(text).map_err(|e| e.to_string())?;
        for p in std::iter::once(&profiles.global).chain(profiles.apps.values()) {
            if !(0.3..=3.).contains(&p.gamma)
                || !(0.3..=3.).contains(&p.eraser_gamma)
                || !(0.0..=0.4).contains(&p.threshold)
                || !(0.5..=1.).contains(&p.full)
                || !(0.2..=1.).contains(&p.size)
                || p.offset.iter().any(|v| !(0.0..=1.).contains(v))
                || p.rotation.is_some_and(|t| t > 3)
                || p.crop.is_some_and(|r| {
                    r.iter().any(|v| !(0..=100000).contains(v)) || r[2] < 30 || r[3] < 30
                })
            {
                return Err("Mapping or pressure settings are out of range.".into());
            }
        }
        Ok(profiles)
    }
}
#[test]
fn profiles_round_trip_without_pairing_data() {
    let mut p = Profiles::default();
    p.apps.insert(
        "org.krita".into(),
        Profile {
            crop: Some([520, 190, 670, 900]),
            ..Default::default()
        },
    );
    let text = ron::to_string(&p).unwrap();
    assert!(!text.contains("pair"));
    let loaded = Profiles::from_backup(&text).unwrap();
    assert_eq!(loaded.apps["org.krita"].crop, Some([520, 190, 670, 900]));
    assert!(Profiles::from_backup(&text.replace("gamma:1.0", "gamma:8.0")).is_err());
}

#[test]
fn preview_keeps_eraser_path_crossing_the_active_edge() {
    let mut s = Settings {
        test: true,
        profile: Profile::default(),
        screen: [0, 0, 1920, 1200],
    };
    // In landscape the active area's top edge is at x=245.5 panel pixels.
    let mut report = [0; 16];
    report[..2].copy_from_slice(&((233. * 16782. / 1986.) as u16).to_le_bytes());
    report[2..4].copy_from_slice(&11188u16.to_le_bytes());
    report[10] = 5;
    let eraser = mapped(report, s);
    assert!(eraser.touch && eraser.y < 0);
    s.test = false;
    assert!(!mapped(report, s).touch);
}
