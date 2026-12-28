#[derive(Default, Clone, Copy)]
struct Finger {
    active: bool,
    x: i32,
    y: i32,
    tool: i32,
}

#[derive(Default)]
pub struct Pinch {
    slots: [Finger; 2],
    slot: usize,
    anchor: Option<f32>,
    last_step: i64,
    blocked: bool,
    gesture: Option<([f32; 2], f32, tablet_link::View)>,
    pub view: tablet_link::View,
    pub changed: bool,
}
impl Pinch {
    pub fn command(&mut self, code: u8, turn: u8) {
        let center = match turn {
            1 => [1073., 1324.],
            2 => [993., 1244.],
            3 => [913., 1324.],
            _ => [993., 1404.],
        };
        self.view = match code {
            b'F' => tablet_link::View::default(),
            b'+' => self.view.moved(center, center, 1.2),
            b'-' => self.view.moved(center, center, 1. / 1.2),
            _ => return,
        };
        self.gesture = None;
        self.changed = true;
    }
    pub fn feed(&mut self, event: &[u8], turn: u8, pen: bool) -> Option<u8> {
        let kind = u16::from_le_bytes([event[8], event[9]]);
        let code = u16::from_le_bytes([event[10], event[11]]);
        let v = i32::from_le_bytes(event[12..16].try_into().unwrap());
        if kind == 3 {
            let f = &mut self.slots[self.slot];
            match code {
                47 => self.slot = v as usize & 1,
                53 => f.x = v,
                54 => f.y = v,
                55 => f.tool = v,
                57 => {
                    f.active = v >= 0;
                    self.anchor = None;
                    self.gesture = None;
                }
                _ => (),
            }
        }
        if kind == 0 && code == 3 {
            *self = Self {
                view: self.view,
                ..Default::default()
            };
        }
        if kind != 0 || code != 0 {
            return None;
        }
        let [a, b] = self.slots;
        if !a.active && !b.active {
            self.blocked = false;
            self.last_step = 0;
            return None;
        }
        let toolbar = |f: Finger| {
            f.active
                && (match turn {
                    1 => f.x,
                    2 => 2648 - f.y,
                    3 => 1986 - f.x,
                    _ => f.y,
                }) < 160
        };
        self.blocked |= pen
            || toolbar(a)
            || toolbar(b)
            || (a.active && a.tool != 0)
            || (b.active && b.tool != 0);
        if self.blocked || !a.active || !b.active {
            return None;
        }
        let span = ((a.x - b.x) as f32).hypot((a.y - b.y) as f32);
        let center = [(a.x + b.x) as f32 * 0.5, (a.y + b.y) as f32 * 0.5];
        let (origin, initial, base) =
            *self
                .gesture
                .get_or_insert((center, span.max(32.), self.view));
        let next = base.moved(origin, center, span / initial);
        if (next.scale - self.view.scale).abs() > 0.003
            || (next.x - self.view.x).abs() > 2.
            || (next.y - self.view.y).abs() > 2.
        {
            self.view = next;
            self.changed = true;
        }
        let delta = span - *self.anchor.get_or_insert(span);
        let time = i32::from_le_bytes(event[..4].try_into().unwrap()) as i64 * 1_000_000
            + i32::from_le_bytes(event[4..8].try_into().unwrap()) as i64;
        if delta.abs() < 150. || time - self.last_step < 85000 {
            return None;
        }
        self.anchor = Some(span);
        self.last_step = time;
        Some(if delta > 0. { b'+' } else { b'-' })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn frame(p: &mut Pinch, x: i32, pen: bool) -> Option<u8> {
        let mut r = [0; 16];
        r[0] = 1;
        r[4..8].copy_from_slice(&((p.last_step + 100000) as i32).to_le_bytes());
        p.slots[1].x = x;
        p.feed(&r, 0, pen)
    }
    #[test]
    fn two_fingers_and_palm_rejection() {
        let mut p = Pinch::default();
        p.slots[0] = Finger {
            active: true,
            x: 200,
            y: 500,
            tool: 0,
        };
        assert_eq!(frame(&mut p, 500, false), None);
        p.slots[1] = p.slots[0];
        assert_eq!(frame(&mut p, 500, false), None);
        assert_eq!(frame(&mut p, 508, false), None);
        assert_eq!(frame(&mut p, 700, false), Some(b'+'));
        assert_eq!(frame(&mut p, 520, false), Some(b'-'));
        assert_eq!(frame(&mut p, 800, true), None);
        assert_eq!(frame(&mut p, 900, false), None);
    }
}
