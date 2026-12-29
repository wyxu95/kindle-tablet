use std::{
    fs::{File, OpenOptions},
    io::{self, Read, Write},
    os::unix::io::AsRawFd,
    sync::mpsc::SyncSender,
};
use tablet_link::Report;

// Clockwise turns from an upright panel. Ignore flat and diagonal readings.
fn upper_edge(x: i32, y: i32) -> Option<u8> {
    if x.abs().max(y.abs()) < 550 || (x.abs() - y.abs()).abs() < 250 {
        return None;
    }
    Some(if y.abs() > x.abs() {
        if y > 0 {
            1
        } else {
            3
        }
    } else if x > 0 {
        2
    } else {
        0
    })
}

fn watch_orientation() {
    let Some(dir) = (0..16)
        .map(|i| format!("/sys/bus/iio/devices/iio:device{i}"))
        .find(|dir| std::path::Path::new(dir).join("in_accel_x_raw").exists())
    else {
        return;
    };
    let axis = |a: char| {
        std::fs::read_to_string(format!("{dir}/in_accel_{a}_raw"))
            .ok()?
            .trim()
            .parse::<i32>()
            .ok()
    };
    let Ok(mut control) = OpenOptions::new().write(true).open("clear") else {
        return;
    };
    let mut previous = None;
    let mut current = None;
    loop {
        let turn = axis('x').zip(axis('y')).and_then(|(x, y)| upper_edge(x, y));
        if let Some(t) = turn {
            if previous == turn && current != turn {
                if control.write_all(&[b'0' + t]).is_err() {
                    break;
                }
                current = turn;
            }
        }
        previous = turn;
        std::thread::sleep(std::time::Duration::from_millis(200));
    }
}

#[derive(Default)]
pub struct Decoder {
    fields: [i16; 8],
    turn: u8,
    contact: bool,
    menu: bool,
}
impl Decoder {
    pub fn feed(&mut self, raw: &[u8]) -> Option<Report> {
        let kind = u16::from_le_bytes([raw[8], raw[9]]);
        let code = u16::from_le_bytes([raw[10], raw[11]]);
        let value = i32::from_le_bytes(raw[12..16].try_into().unwrap()) as i16;
        let f = &mut self.fields;
        match (kind, code) {
            (3, 0) => f[0] = value,
            (3, 1) => f[1] = value,
            (3, 24) => f[2] = value,
            (3, 26) => f[3] = value,
            (3, 27) => f[4] = value,
            (1, _) => {
                let mask = match code {
                    330 => 1,
                    320 => 2,
                    321 => 4,
                    331 => 8,
                    332 => 16,
                    _ => return None,
                };
                if value == 0 {
                    f[5] &= !mask
                } else {
                    f[5] |= mask
                }
            }
            (0, 3) => {
                eprintln!("SYN_DROPPED");
                f[5] = 0;
            }
            (0, 0) => {
                f[7] = f[7].wrapping_add(1);
                let mut out = [0; 16];
                for (bytes, field) in out.chunks_exact_mut(2).zip(f.iter()) {
                    bytes.copy_from_slice(&field.to_le_bytes());
                }
                out[11] = 4 | self.turn; // orientation present + two clockwise turn bits
                let depth = match self.turn {
                    1 => f[0],
                    2 => 22376 - f[1],
                    3 => 16782 - f[0],
                    _ => f[1],
                };
                let down = f[5] & 1 != 0;
                if !self.contact && down {
                    self.menu = depth < 1184 && f[5] & 4 == 0;
                }
                self.contact = down;
                if !down {
                    self.menu = false;
                }
                if depth < 1184 || self.menu {
                    out[10] &= !1;
                }
                if self.menu {
                    out[10] |= 32;
                }
                return Some(out);
            }
            _ => (),
        }
        None
    }
}

pub fn capture(tx: SyncSender<Report>) -> io::Result<()> {
    let mut clear = OpenOptions::new().read(true).write(true).open("clear")?;
    let mut display = OpenOptions::new().write(true).open("events")?;
    let mut input = File::open("/dev/input/stylus")?;
    let touch = File::open("/dev/input/touch").ok();
    let mut pinch = crate::touch::Pinch::default();
    let mut control_gestures = crate::touch::Pinch::default();
    let mut control_mode = false;
    let mut displayed_mode = false;
    let mut decoder = Decoder::default();
    let saved = std::fs::read("orientation")
        .ok()
        .and_then(|b| b.first().copied())
        .filter(|&t| t < 4)
        .unwrap_or(1);
    let mut turn = saved;
    decoder.turn = 255;
    // Each IIO axis read can take 115 ms. Keep it off the pen thread.
    std::thread::spawn(watch_orientation);
    let mut buf = [0; 4096];
    let mut fds = [
        libc::pollfd {
            fd: input.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        },
        libc::pollfd {
            fd: display.as_raw_fd(),
            events: 0,
            revents: 0,
        },
        libc::pollfd {
            fd: clear.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        },
        libc::pollfd {
            fd: touch.as_ref().map_or(-1, AsRawFd::as_raw_fd),
            events: libc::POLLIN,
            revents: 0,
        },
    ];
    unsafe {
        libc::fcntl(display.as_raw_fd(), libc::F_SETFL, libc::O_NONBLOCK);
    }
    loop {
        if displayed_mode != control_mode {
            let frame = tablet_link::control(tablet_link::CONTROL_MODE, u8::from(control_mode));
            if display.write_all(&frame).is_ok() {
                displayed_mode = control_mode;
            }
        }
        if pinch.changed {
            let mut frame = pinch.view.report();
            frame[13] = decoder.turn & 3;
            if display.write_all(&frame).is_ok() {
                if tx.send(frame).is_err() {
                    break;
                }
                pinch.changed = false;
            }
        }
        if decoder.turn != turn && decoder.fields[5] & 1 == 0 {
            let mut rotation = [0u8; 16];
            rotation[0] = turn;
            rotation[12] = 2; // orientation update
            if display.write_all(&rotation).is_ok() {
                decoder.turn = turn;
                pinch.changed = true;
                if tx.send(rotation).is_err() {
                    break;
                }
                let _ = std::fs::write("orientation", [turn]);
            }
        }
        if unsafe {
            libc::poll(
                fds.as_mut_ptr(),
                fds.len() as _,
                if displayed_mode == control_mode {
                    -1
                } else {
                    25
                },
            )
        } < 0
        {
            return Err(io::Error::last_os_error());
        }
        if fds[1].revents != 0 {
            break;
        }
        if fds[2].revents & libc::POLLIN != 0 {
            let mut cmd = [0];
            clear.read_exact(&mut cmd)?;
            match cmd[0] {
                b'0'..=b'3' => turn = cmd[0] - b'0',
                b'H' | b'T' => {
                    control_mode = cmd[0] == b'H';
                }
                b'V' => {
                    let mut frame = [0; 16];
                    clear.read_exact(&mut frame)?;
                    if let Some(v) = tablet_link::View::decode(frame) {
                        if decoder.fields[5] & 1 == 0 && frame[13] == decoder.turn {
                            pinch.view = v;
                            pinch.changed = true;
                        }
                    }
                }
                b'C' => {
                    if tx.send(tablet_link::CLEAR_CANVAS).is_err() {
                        break;
                    }
                }
                index @ b'a'..=b'c' if decoder.fields[5] & 1 == 0 => {
                    if tx
                        .send(tablet_link::control(tablet_link::SWITCH, index - b'a'))
                        .is_err()
                    {
                        break;
                    }
                }
                key if b"URBE[]+-FD".contains(&key) && decoder.fields[5] & 1 == 0 => {
                    if !control_mode {
                        pinch.command(key, decoder.turn);
                    }
                    if tx
                        .send(tablet_link::control(tablet_link::ACTION, key))
                        .is_err()
                    {
                        break;
                    }
                }
                _ => (),
            }
            continue;
        }
        if fds[3].revents & libc::POLLIN != 0 {
            let n = touch.as_ref().unwrap().read(&mut buf)?;
            for e in buf[..n].chunks_exact(16) {
                let gesture = if control_mode {
                    &mut control_gestures
                } else {
                    &mut pinch
                };
                if let Some(key) = gesture.feed(e, decoder.turn, decoder.fields[5] & 7 != 0) {
                    if tx
                        .send(tablet_link::control(tablet_link::ACTION, key))
                        .is_err()
                    {
                        return Ok(());
                    }
                }
            }
        }
        if fds[3].revents & (libc::POLLERR | libc::POLLHUP) != 0 {
            fds[3].fd = -1;
        }
        if fds[0].revents == 0 {
            continue;
        }
        let n = input.read(&mut buf)?;
        if n == 0 {
            break;
        }
        for event in buf[..n].chunks_exact(16) {
            if let Some(report) = decoder.feed(event) {
                let mut remote = report;
                if report[10] & 32 != 0 {
                    remote[10] = 0;
                }
                if tx.try_send(remote).is_err() {
                    return Err(io::Error::other("transmission queue full"));
                }
                if let Err(e) = display.write_all(&report) {
                    if e.kind() != io::ErrorKind::WouldBlock {
                        return Err(e);
                    }
                }
            }
        }
    }
    Ok(())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn senses_the_upper_edge_and_holds_when_flat() {
        assert_eq!(upper_edge(-24, 1306), Some(1));
        assert_eq!(upper_edge(30, -900), Some(3));
        assert_eq!(upper_edge(1200, 10), Some(2));
        assert_eq!(upper_edge(-1200, 10), Some(0));
        assert_eq!(upper_edge(-16, -3), None);
        assert_eq!(upper_edge(950, 940), None);
    }
    #[test]
    fn only_toolbar_edge_is_excluded() {
        for (turn, x, y) in [
            (0, 8391, 100),
            (1, 100, 11188),
            (2, 8391, 22200),
            (3, 16700, 11188),
        ] {
            let mut d = Decoder::default();
            d.fields[0] = x;
            d.fields[1] = y;
            d.fields[5] = 3;
            d.turn = turn;
            let frame = d.feed(&[0; 16]).unwrap();
            assert_eq!(frame[10], 34);
            d.fields[5] = 2;
            d.feed(&[0; 16]);
            d.fields[5] = 3;
            assert_eq!(frame[11], 4 | turn);
            d.turn = (turn + 2) % 4;
            assert_eq!(d.feed(&[0; 16]).unwrap()[10], 3);
        }
    }
    #[test]
    fn flipped_pen_is_an_eraser_until_it_leaves() {
        let mut d = Decoder::default();
        for (code, v) in [(321u16, 1), (330, 1), (320, 0)] {
            let mut raw = [0; 16];
            raw[8] = 1;
            raw[10..12].copy_from_slice(&code.to_le_bytes());
            raw[12] = v;
            d.feed(&raw);
        }
        assert_eq!(d.feed(&[0; 16]).unwrap()[10], 4);
        let mut y = [0; 16];
        y[8] = 3;
        y[10] = 1;
        y[13] = 20;
        d.feed(&y);
        assert_eq!(d.feed(&[0; 16]).unwrap()[10], 5);
    }
}
