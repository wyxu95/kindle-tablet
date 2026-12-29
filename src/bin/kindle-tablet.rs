#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
use eframe::egui;
#[path = "tablet/mapping.rs"]
mod mapping;
use mapping::*;
#[path = "tablet/panel.rs"]
mod panel;
use panel::Panel;
#[path = "tablet/actions.rs"]
mod actions;
use actions::{Chord, Preview, DEFAULT_KEYS, KEYS};
use std::{
    fs,
    io::{self, Read, Write},
    net::{TcpStream, UdpSocket},
    path::PathBuf,
    sync::{Arc, Mutex},
    thread,
    time::{Duration, Instant},
};
use tablet_link::{Link, Report, FOUND, HELLO, PORT};
#[cfg(target_os = "macos")]
#[path = "../platform_macos.rs"]
mod platform;
#[cfg(target_os = "windows")]
#[path = "../platform_windows.rs"]
mod platform;

#[derive(Default, Copy, Clone)]
struct PenState {
    x: i32,
    y: i32,
    pressure: i32,
    tilt_x: i32,
    tilt_y: i32,
    touch: bool,
    eraser: bool,
    tool_pen: bool,
    stylus1: bool,
    stylus2: bool,
    width_step: i8,
    drawn_scale: f32,
}
impl PenState {
    fn in_range(self) -> bool {
        self.tool_pen || self.eraser
    }
}
#[derive(Default)]
struct Stats {
    sequence: Option<u16>,
    lost: u64,
    count: u64,
    started: Option<Instant>,
    hz: f32,
}
impl Stats {
    fn receive(&mut self, r: Report) {
        let n = u16::from_le_bytes([r[14], r[15]]);
        if let Some(prev) = self.sequence.replace(n) {
            self.lost += n.wrapping_sub(prev).saturating_sub(1) as u64;
        }
        self.count += 1;
        let elapsed = self
            .started
            .get_or_insert_with(Instant::now)
            .elapsed()
            .as_secs_f32();
        if elapsed >= 1. {
            self.hz = self.count as f32 / elapsed;
            self.started = Some(Instant::now());
            self.count = 0;
        }
    }
}
struct State {
    status: String,
    settings: Settings,
    pressure: f32,
    raw: f32,
    pen: PenState,
    turn: u8,
    strokes: Vec<PenState>,
    preview: Preview,
    keys: [Option<Chord>; 9],
    next_display: bool,
    stats: Stats,
}
impl State {
    fn consume_control(&mut self, report: Report) -> bool {
        if report[12] == tablet_link::VIEW {
            if let Some(v) = tablet_link::View::decode(report) {
                self.preview.view = v;
            }
            return true;
        }
        if report[12] == 2 {
            self.turn = report[0] & 3;
            return true;
        }
        if report != tablet_link::CLEAR_CANVAS {
            return false;
        }
        if self.settings.test {
            self.strokes.clear();
            self.preview.redo.clear();
            self.pressure = 0.;
        }
        true
    }
}
type Shared = Arc<Mutex<State>>;
fn key_path() -> PathBuf {
    let root = std::env::var_os(if cfg!(windows) {
        "LOCALAPPDATA"
    } else {
        "HOME"
    })
    .unwrap();
    PathBuf::from(root).join(".kindle-tablet").join("pair")
}
fn usb_port() -> Option<String> {
    serialport::available_ports().ok()?.into_iter().find(|p|matches!(&p.port_type,serialport::SerialPortType::UsbPort(i) if i.vid==0x1949 && i.pid==0x9981)).map(|p|p.port_name)
}
enum Device {
    Usb(Box<dyn serialport::SerialPort>),
    Wifi(Link),
}
fn client_id() -> io::Result<[u8; 8]> {
    let path = key_path().with_file_name("client-id");
    if !path.exists() {
        fs::create_dir_all(path.parent().unwrap())?;
        let mut id = [0; 8];
        getrandom::fill(&mut id).map_err(|e| io::Error::other(e.to_string()))?;
        fs::write(&path, id)?;
    }
    fs::read(path)?
        .try_into()
        .map_err(|_| io::Error::other("Invalid computer ID"))
}
fn connect() -> io::Result<Device> {
    let id = client_id()?;
    if let Some(port) = usb_port() {
        let mut serial = serialport::new(port, 115200)
            .timeout(Duration::from_millis(800))
            .open()?;
        serial.clear(serialport::ClearBuffer::Input)?;
        serial.write_all(&id)?;
        serial.write_all(HELLO)?;
        let mut reply = [0; 64];
        serial.read_exact(&mut reply[..FOUND.len()])?;
        if &reply[..FOUND.len()] != FOUND {
            return Err(io::Error::other("USB handshake failed"));
        }
        let mut key = [0; 32];
        serial.read_exact(&mut key)?;
        let path = key_path();
        fs::create_dir_all(path.parent().unwrap())?;
        let mut file = fs::OpenOptions::new();
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            file.mode(0o600);
        }
        file.write(true)
            .truncate(true)
            .create(true)
            .open(path)?
            .write_all(&key)?;
        return Ok(Device::Usb(serial));
    }
    let key: [u8; 32] = fs::read(key_path())
        .map_err(|_| io::Error::other("Connect by USB to pair for the first time."))?
        .try_into()
        .map_err(|_| io::Error::other("Reconnect by USB to pair again."))?;
    let udp = UdpSocket::bind("0.0.0.0:0")?;
    udp.set_broadcast(true)?;
    udp.set_read_timeout(Some(Duration::from_millis(400)))?;
    #[cfg(windows)]
    for interface in if_addrs::get_if_addrs().unwrap_or_default() {
        if let if_addrs::IfAddr::V4(v4) = interface.addr {
            if v4.ip.is_private() {
                if let Some(broadcast) = v4.broadcast {
                    let _ = udp.send_to(HELLO, (broadcast, PORT));
                }
            }
        }
    }
    let _ = udp.send_to(HELLO, ("255.255.255.255", PORT));
    let mut reply = [0; 64];
    let (n, peer) = udp
        .recv_from(&mut reply)
        .map_err(|_| io::Error::other("Open Kindle Tablet in your Kindle library."))?;
    if &reply[..n] != FOUND {
        return Err(io::Error::other("Waiting for the tablet"));
    }
    let stream = TcpStream::connect_timeout(&peer, Duration::from_millis(500))?;
    let mut link = Link::connect(stream, &key, true)?;
    let mut intro = tablet_link::control(tablet_link::IDENTIFY, 0);
    intro[..8].copy_from_slice(&id);
    link.send(&intro)?;
    Ok(Device::Wifi(link))
}
fn session(shared: &Shared, ctx: &egui::Context) -> io::Result<()> {
    let mut dev = connect()?;
    shared.lock().unwrap().stats = Stats::default();
    let usb = matches!(dev, Device::Usb(_));
    shared.lock().unwrap().status = if usb {
        "USB connected"
    } else {
        "Wi-Fi connected"
    }
    .into();
    let mut assist = Assist::default();
    let mut standby = false;
    let mut sent_mode = None;
    let mut output = None;
    let mut last = None;
    let mut target = None;
    let mut check = Instant::now();
    loop {
        let r = match &mut dev {
            Device::Usb(port) => {
                let mut buf = [0; 16];
                port.read_exact(&mut buf)?;
                buf
            }
            Device::Wifi(net) => {
                if check.elapsed() > Duration::from_secs(1) {
                    check = Instant::now();
                    if usb_port().is_some() {
                        return Ok(());
                    }
                }
                net.receive()?
            }
        };
        if output.is_some() && shared.lock().unwrap().settings.test {
            output = None;
        }
        let inactive = r[12] == tablet_link::STANDBY;
        if inactive != standby {
            standby = inactive;
            assist = Assist::default();
            output = None;
            last = None;
            let mut d = shared.lock().unwrap();
            d.status = format!(
                "{} {}",
                if usb { "USB" } else { "Wi-Fi" },
                if standby { "standby" } else { "connected" }
            );
            d.pen = PenState::default();
            d.stats = Stats::default();
            d.pressure = 0.;
            d.raw = 0.;
            if d.strokes.last().is_some_and(|p| p.touch) {
                d.strokes.push(PenState::default());
            }
        }
        let command = {
            let mut d = shared.lock().unwrap();
            let control = !d.settings.test;
            if sent_mode != Some(control) {
                sent_mode = Some(control);
                Some(tablet_link::control(
                    tablet_link::CONTROL_MODE,
                    u8::from(control),
                ))
            } else if !inactive && !control && std::mem::take(&mut d.preview.moved) {
                let mut msg = d.preview.view.report();
                msg[13] = d.turn;
                Some(msg)
            } else {
                None
            }
        };
        if let Some(frame) = command {
            match &mut dev {
                Device::Usb(port) => port.write_all(&frame)?,
                Device::Wifi(net) => net.send(&frame)?,
            }
        }
        if inactive {
            continue;
        }
        if r[12] == tablet_link::HEARTBEAT {
            shared.lock().unwrap().turn = r[0] & 3;
            continue;
        }
        if r[12] == 0 && last == Some(r) {
            continue;
        }
        last = Some(r);
        ctx.request_repaint_after(Duration::from_millis(8));
        let mut data = shared.lock().unwrap();
        if data.consume_control(r) {
            continue;
        }
        if r[12] == tablet_link::ACTION {
            if r[0] == b'D' {
                data.next_display = true;
            } else if data.settings.test {
                data.preview_action(r[0]);
            } else if let Some(i) = KEYS.iter().position(|k| *k == r[0]) {
                if let Some(chord) = data.keys[i] {
                    drop(data);
                    actions::send(chord)?;
                }
            }
            continue;
        }
        if r[12] != 0 {
            continue;
        }
        data.stats.receive(r);
        let s = data.settings;
        let mut pen = mapped(r, s);
        assist.process(&mut pen, data.pen, s, r[10] & 8 != 0);
        if s.test && pen.touch {
            if data.preview.erase {
                pen.eraser = true;
            }
            pen.width_step = data.preview.brush;
            data.preview.redo.clear();
        }
        data.raw = u16::from_le_bytes([r[4], r[5]]) as f32 / 4095.;
        data.turn = orientation(r);
        data.pen = pen;
        data.pressure = pen.pressure as f32 / 4095.;
        if s.test {
            output = None;

            if pen.touch || data.strokes.last().is_some_and(|p| p.touch) {
                let stored = actions::store_point(pen, r, data.preview.view);
                data.strokes.push(stored);
            }
            continue;
        }
        drop(data);
        if output.is_none() && !pen.in_range() {
            continue;
        }
        if output.is_none() || target != Some(s.screen) {
            drop(output.take());
            let mut device = platform::Output::new(65535, 65535, 4095)?;
            device.target(s.screen);
            target = Some(s.screen);
            output = Some(device);
        }
        output.as_mut().unwrap().push(pen)?;
    }
}
fn main() -> eframe::Result {
    let screens = platform::displays();
    let state = Arc::new(Mutex::new(State {
        status: "Connecting…".into(),
        settings: Settings {
            profile: Profile::default(),
            test: std::env::args().any(|a| a == "--test-pad"),
            screen: screens[0],
        },
        pressure: 0.,
        raw: 0.,
        pen: PenState::default(),
        turn: 1,
        strokes: vec![],
        preview: Preview::default(),
        keys: DEFAULT_KEYS.map(Chord::parse),
        next_display: false,
        stats: Stats::default(),
    }));
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            // The canvas picker shares the main window’s GL configuration.
            .with_transparent(true)
            .with_inner_size([940., 650.])
            .with_min_inner_size([780., 560.]),
        ..Default::default()
    };
    eframe::run_native(
        "Kindle Tablet",
        options,
        Box::new(move |cc| {
            egui_system_fonts::add_with_region(
                &cc.egui_ctx,
                egui_system_fonts::FontRegion::SimplifiedChinese,
                egui_system_fonts::FontStyle::Sans,
            );
            let panel = Panel::new(state.clone(), screens, cc);
            let ctx = cc.egui_ctx.clone();
            let worker = state.clone();
            thread::spawn(move || loop {
                if let Err(e) = session(&worker, &ctx) {
                    let mut s = worker.lock().unwrap();
                    s.status = e.to_string();
                    s.pressure = 0.;
                    s.raw = 0.;
                    s.pen = PenState::default();
                    if s.strokes.last().is_some_and(|p| p.touch) {
                        s.strokes.push(PenState::default());
                    }
                    drop(s);
                    thread::sleep(Duration::from_millis(600));
                }
            });
            Ok(Box::new(panel))
        }),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sample(x: i16, y: i16, flags: u8) -> Report {
        let mut r = [0; 16];
        r[..2].copy_from_slice(&x.to_le_bytes());
        r[2..4].copy_from_slice(&y.to_le_bytes());
        r[4..6].copy_from_slice(&2048i16.to_le_bytes());
        r[10] = flags;
        r
    }
    const SETTINGS: Settings = Settings {
        profile: Profile::DEFAULT,
        test: true,
        screen: [0, 0, 1920, 1080],
    };
    #[test]
    fn preserves_circle_and_rubber() {
        let center = mapped(sample(8391, 11188, 5), SETTINGS);
        let right = mapped(sample(8391, 10188, 5), SETTINGS);
        let down = mapped(sample(9391, 11188, 5), SETTINGS);
        assert!(center.touch && center.eraser && !center.tool_pen);
        assert_eq!(center.pressure, 2048);
        assert!(
            ((right.x - center.x) as f32 * SETTINGS.aspect() - (down.y - center.y) as f32).abs()
                < 2.
        );
        assert!(!mapped(sample(8391, 11188, 4), SETTINGS).touch);
    }
    #[test]
    fn clear_resets_only_the_test_canvas_and_accepts_more_ink() {
        let mut data = State {
            status: String::new(),
            settings: SETTINGS,
            pressure: 0.5,
            raw: 0.,
            pen: PenState::default(),
            turn: 1,
            strokes: vec![PenState::default()],
            preview: Preview::default(),
            keys: DEFAULT_KEYS.map(Chord::parse),
            next_display: false,
            stats: Stats::default(),
        };
        let mut turn = [0; 16];
        turn[0] = 3;
        turn[12] = 2;
        assert!(data.consume_control(turn));
        assert_eq!(data.turn, 3);
        assert_eq!(data.strokes.len(), 1);
        let mut clear = [0; 16];
        clear[12] = 1;
        assert!(data.consume_control(clear));
        assert!(data.strokes.is_empty());
        assert_eq!(data.pressure, 0.);
        let next = sample(8391, 11188, 3);
        assert!(!data.consume_control(next));
        data.strokes.push(mapped(next, data.settings));
        assert!(data.strokes[0].touch);
        data.settings.test = false;
        assert!(data.consume_control(clear));
        assert_eq!(data.strokes.len(), 1);
    }

    #[test]
    fn outside_active_area_does_not_click() {
        assert!(!mapped(sample(0, 11188, 3), SETTINGS).touch);
        assert!(mapped(sample(8391, 11188, 3), SETTINGS).touch);
    }
}

#[cfg(all(test, target_os = "windows"))]
#[path = "tablet/windows_test.rs"]
mod windows_test;
