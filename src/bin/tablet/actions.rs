use super::*;

pub const KEY_NAMES: [&str; 9] = [
    "Undo",
    "Redo",
    "Brush",
    "Eraser",
    "Brush smaller",
    "Brush larger",
    "Zoom out",
    "Zoom in",
    "Reset zoom",
];
pub const KEYS: &[u8; 9] = b"URBE[]-+F";
pub const DEFAULT_KEYS: [&str; 9] = [
    "Mod+Z",
    "Mod+Shift+Z",
    "B",
    "E",
    "[",
    "]",
    "Mod+-",
    "Mod+=",
    "Mod+0",
];

#[derive(Debug, Default, PartialEq, Clone, Copy)]
pub struct Chord {
    pub key: u16,
    pub primary: bool,
    pub shift: bool,
    pub alt: bool,
    pub control: bool,
}
impl Chord {
    pub fn parse(text: &str) -> Option<Self> {
        let mut chord = Self::default();
        let lower = text.trim().to_ascii_lowercase();
        let mut parts = lower.split('+');
        let key = parts.next_back()?.trim();
        for part in parts {
            match part.trim() {
                "mod" | "cmd" => chord.primary = true,
                "ctrl" => chord.control = true,
                "shift" => chord.shift = true,
                "alt" | "option" => chord.alt = true,
                _ => return None,
            }
        }
        let name = match key {
            "space" => b' ',
            "tab" => b'\t',
            "esc" => 27,
            _ if key.len() == 1 => key.as_bytes()[0],
            _ => return None,
        };
        let index = b"abcdefghijklmnopqrstuvwxyz0123456789[]-= \t\x1b"
            .iter()
            .position(|k| *k == name)?;
        #[cfg(target_os = "macos")]
        let codes = [
            0, 11, 8, 2, 14, 3, 5, 4, 34, 38, 40, 37, 46, 45, 31, 35, 12, 15, 1, 17, 32, 9, 13, 7,
            16, 6, 29, 18, 19, 20, 21, 23, 22, 26, 28, 25, 33, 30, 27, 24, 49, 48, 53,
        ];
        #[cfg(target_os = "windows")]
        let codes = [
            65, 66, 67, 68, 69, 70, 71, 72, 73, 74, 75, 76, 77, 78, 79, 80, 81, 82, 83, 84, 85, 86,
            87, 88, 89, 90, 48, 49, 50, 51, 52, 53, 54, 55, 56, 57, 219, 221, 189, 187, 32, 9, 27,
        ];
        chord.key = codes[index];
        Some(chord)
    }
}
#[cfg(target_os = "macos")]
pub fn send(chord: Chord) -> io::Result<()> {
    use std::ffi::c_void;
    #[link(name = "CoreGraphics", kind = "framework")]
    unsafe extern "C" {
        fn CGEventCreateKeyboardEvent(src: *const c_void, key: u16, down: bool) -> *mut c_void;
        fn CGEventSetFlags(event: *mut c_void, flags: u64);
        fn CGEventPost(tap: i32, event: *mut c_void);
        fn CFRelease(obj: *const c_void);
    }
    let flags = (u64::from(chord.primary) << 20)
        | (u64::from(chord.shift) << 17)
        | (u64::from(chord.alt) << 19)
        | (u64::from(chord.control) << 18);
    unsafe {
        let down = CGEventCreateKeyboardEvent(std::ptr::null(), chord.key, true);
        let up = CGEventCreateKeyboardEvent(std::ptr::null(), chord.key, false);
        for event in [down, up] {
            if !event.is_null() {
                if !down.is_null() && !up.is_null() {
                    CGEventSetFlags(event, flags);
                    CGEventPost(0, event);
                }
                CFRelease(event);
            }
        }
        if down.is_null() || up.is_null() {
            return Err(io::Error::other("Could not create keyboard events"));
        }
    }
    Ok(())
}
#[cfg(target_os = "windows")]
pub fn send(chord: Chord) -> io::Result<()> {
    use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
    let mut keys = vec![];
    if chord.primary || chord.control {
        keys.push(VK_CONTROL)
    }
    if chord.shift {
        keys.push(VK_SHIFT)
    }
    if chord.alt {
        keys.push(VK_MENU)
    }
    keys.push(chord.key);
    let mut events = vec![];
    for (i, &vk) in keys.iter().chain(keys.iter().rev()).enumerate() {
        events.push(INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    dwFlags: if i < keys.len() { 0 } else { KEYEVENTF_KEYUP },
                    ..Default::default()
                },
            },
        });
    }
    let n = unsafe {
        SendInput(
            events.len() as u32,
            events.as_ptr(),
            std::mem::size_of::<INPUT>() as i32,
        )
    };
    if n != events.len() as u32 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[derive(Default)]
pub struct Preview {
    pub view: tablet_link::View,
    pub moved: bool,
    pub brush: i8,
    pub erase: bool,
    pub redo: Vec<Vec<PenState>>,
}
impl State {
    pub fn preview_action(&mut self, code: u8) {
        if self.pen.touch {
            return;
        }
        match code {
            b'U' => {
                if let Some(last) = self.strokes.iter().rposition(|p| p.touch) {
                    let start = self.strokes[..last]
                        .iter()
                        .rposition(|p| !p.touch)
                        .map_or(0, |i| i + 1);
                    self.preview.redo.push(self.strokes.split_off(start));
                }
            }
            b'R' => {
                if let Some(part) = self.preview.redo.pop() {
                    self.strokes.extend(part);
                }
            }
            b'B' => self.preview.erase = false,
            b'E' => self.preview.erase = true,
            b'[' => self.preview.brush = (self.preview.brush - 1).max(-5),
            b']' => self.preview.brush = (self.preview.brush + 1).min(6),
            _ => (),
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shortcut_whitelist() {
        for text in DEFAULT_KEYS {
            assert!(Chord::parse(text).is_some());
        }
        assert!(Chord::parse("Mod+Shift+Z").unwrap().shift);
        assert!(Chord::parse("unsupported+Z").is_none());
        assert!(Chord::parse("").is_none());
    }
}

// Convert the Kindle's physical pixel transform to the selected drawing rectangle.
pub fn preview_view(v: tablet_link::View, s: Settings, physical: u8) -> tablet_link::View {
    let t = s.profile.rotation.unwrap_or(physical);
    let [l, top, w, h] = s.area(t, physical);
    let (a, b) = (v.x / 1986., v.y / 2648.);
    let d = 1. - v.scale;
    let (x, y) = match t {
        1 => (d - b, a),
        2 => (d - a, d - b),
        3 => (b, d - a),
        _ => (a, b),
    };
    tablet_link::View {
        scale: v.scale,
        x: (x - l * d) / w,
        y: (y - top * d) / h,
    }
}
pub fn physical_view(v: tablet_link::View, s: Settings, physical: u8) -> tablet_link::View {
    let t = s.profile.rotation.unwrap_or(physical);
    let [l, top, w, h] = s.area(t, physical);
    let d = 1. - v.scale;
    let (a, b) = (v.x * w + l * d, v.y * h + top * d);
    let (x, y) = match t {
        1 => (b, d - a),
        2 => (d - a, d - b),
        3 => (d - b, a),
        _ => (a, b),
    };
    tablet_link::View {
        scale: v.scale,
        x: x * 1986.,
        y: y * 2648.,
    }
}
// Keep history in Kindle coordinates, independent of the current application,
// display and tablet orientation. Fixed point retains subpixel positions at 8x.
pub fn store_point(mut point: PenState, report: Report, view: tablet_link::View) -> PenState {
    let a = u16::from_le_bytes([report[0], report[1]]) as f32;
    let b = u16::from_le_bytes([report[2], report[3]]) as f32;
    point.x = (((a * 1986. / 16782.).floor() - view.x) * 256. / view.scale).round() as i32;
    point.y = (((b * 2648. / 22376.).floor() - view.y) * 256. / view.scale).round() as i32;
    point.drawn_scale = view.scale;
    point
}
pub fn project(point: PenState, view: tablet_link::View, t: u8) -> [f32; 2] {
    let a = (point.x as f32 * view.scale / 256. + view.x) / 1986.;
    let b = (point.y as f32 * view.scale / 256. + view.y) / 2648.;
    match t {
        1 => [1. - b, a],
        2 => [1. - a, 1. - b],
        3 => [b, 1. - a],
        _ => [a, b],
    }
}
#[test]
fn preview_anchor_matches_raw_touch_and_pen_after_rotation() {
    let settings = Settings {
        screen: [0, 0, 1920, 1200],
        test: true,
        profile: Profile::default(),
    };
    let raw = tablet_link::View::default().moved([740., 1130.], [810., 1090.], 1.7);
    for t in 0..4 {
        let v = preview_view(raw, settings, t);
        let back = physical_view(v, settings, t);
        assert!((back.x - raw.x).abs() < 0.001 && (back.y - raw.y).abs() < 0.001);
        let mut r = [0; 16];
        r[0..2].copy_from_slice(&((810f32 * 16782. / 1986.).ceil() as u16).to_le_bytes());
        r[2..4].copy_from_slice(&((1090f32 * 22376. / 2648.).ceil() as u16).to_le_bytes());
        let mark = store_point(PenState::default(), r, raw);
        let [x, y] = project(mark, tablet_link::View::default(), t);
        let (a, b) = (740. / 1986., 1130. / 2648.);
        let expected = [(a, b), (1. - b, a), (1. - a, 1. - b), (b, 1. - a)][t as usize];
        assert!((x - expected.0).abs() < 0.00001 && (y - expected.1).abs() < 0.00001);
    }
}
