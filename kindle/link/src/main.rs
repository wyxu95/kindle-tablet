mod pen;
mod touch;
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    net::{TcpListener, UdpSocket},
    os::unix::{fs::OpenOptionsExt, io::AsRawFd},
    thread,
    time::{Duration, Instant},
};
use tablet_link::{control, Link, Report, FOUND, HEARTBEAT, HELLO, PORT, STANDBY, SWITCH};

enum Transport {
    Usb(File),
    Wifi(std::net::IpAddr, Link),
}
impl Transport {
    fn send(&mut self, r: &Report) -> io::Result<()> {
        match self {
            Self::Usb(port) => port.write_all(r),
            Self::Wifi(_, link) => link.send(r),
        }
    }
    fn label(&self) -> String {
        match self {
            Self::Usb(_) => "USB".into(),
            Self::Wifi(ip, _) => ip.to_string(),
        }
    }
}
struct Host {
    id: u64,
    port: Transport,
    control: bool,
}

#[derive(Default)]
struct Computers {
    hosts: Vec<Host>,
    selected: Option<u64>,
    lost_at: Option<Instant>,
}

impl Computers {
    fn select(&mut self, id: u64) {
        if self.selected == Some(id) {
            return;
        }
        if let Some(old) = self.hosts.iter_mut().find(|h| Some(h.id) == self.selected) {
            let _ = old.port.send(&control(STANDBY, 0));
        }
        self.selected = Some(id);
        self.lost_at = None;
    }
    fn join(&mut self, host: Host) {
        if let Some(slot) = self.hosts.iter_mut().find(|h| h.id == host.id) {
            if matches!(slot.port, Transport::Wifi(..)) || matches!(host.port, Transport::Usb(_)) {
                *slot = host;
            }
        } else if self.hosts.len() < 3 || matches!(host.port, Transport::Usb(_)) {
            if self.selected.is_none() {
                self.selected = Some(host.id);
            }
            self.hosts.push(host);
        }
    }
    fn refresh(&mut self, now: Instant, serial_buf: &mut Vec<u8>) -> Option<Report> {
        let mut update = None;
        self.hosts.retain_mut(|host| {
            let received = match &mut host.port {
                Transport::Wifi(_, l) => match l.try_receive() {
                    Ok(r) => r,
                    Err(_) => return false,
                },
                Transport::Usb(port) => {
                    let mut buf = [0u8; 64];
                    match port.read(&mut buf) {
                        Ok(0) => {
                            serial_buf.clear();
                            return false;
                        }
                        Ok(n) => serial_buf.extend_from_slice(&buf[..n]),
                        Err(e) if e.kind() == io::ErrorKind::WouldBlock => (),
                        Err(_) => {
                            serial_buf.clear();
                            return false;
                        }
                    }
                    if serial_buf.ends_with(HELLO) {
                        serial_buf.clear();
                        return false;
                    }
                    if serial_buf.len() < 16 {
                        return true;
                    }
                    let r: Report = serial_buf[..16].try_into().unwrap();
                    serial_buf.drain(..16);
                    Some(r)
                }
            };
            if let Some(frame) =
                received.filter(|r| r[12] == tablet_link::CONTROL_MODE && r[0] <= 1)
            {
                host.control = frame[0] == 1;
            }
            if Some(host.id) == self.selected {
                if let Some(r) = received.filter(|&r| tablet_link::View::decode(r).is_some()) {
                    update = Some(r);
                }
            }
            true
        });
        if self.hosts.iter().any(|h| Some(h.id) == self.selected) {
            self.lost_at = None;
        } else if now.duration_since(*self.lost_at.get_or_insert(now)) >= Duration::from_secs(3) {
            self.selected = self.hosts.first().map(|h| h.id);
        }
        update
    }
    fn control_mode(&self) -> bool {
        self.hosts
            .iter()
            .any(|h| Some(h.id) == self.selected && h.control)
    }
    fn status(&self) -> String {
        let mut label = self
            .hosts
            .iter()
            .find(|h| Some(h.id) == self.selected)
            .map_or_else(
                || "Offline".to_owned(),
                |h| format!("{}  ({})", h.port.label(), self.hosts.len()),
            );
        for h in &self.hosts {
            label.push('\n');
            if Some(h.id) == self.selected {
                label.push_str("* ");
            }
            label.push_str(&h.port.label());
        }
        label
    }
}

fn serial() -> io::Result<File> {
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .custom_flags(libc::O_NONBLOCK | libc::O_NOCTTY)
        .open("/dev/ttyGS0")?;
    unsafe {
        let mut attrs = std::mem::zeroed();
        if libc::tcgetattr(file.as_raw_fd(), &mut attrs) != 0 {
            return Err(io::Error::last_os_error());
        }
        libc::cfmakeraw(&mut attrs);
        if libc::tcsetattr(file.as_raw_fd(), libc::TCSANOW, &attrs) != 0 {
            return Err(io::Error::last_os_error());
        }
    }
    Ok(file)
}

fn main() -> io::Result<()> {
    let key_path = "/var/local/kindle-tablet/pair";
    if !std::path::Path::new(key_path).exists() {
        let mut key = [0; 32];
        getrandom::fill(&mut key).unwrap();
        fs::write(key_path, key)?;
    }
    let key: [u8; 32] = fs::read(key_path)?
        .try_into()
        .map_err(|_| io::Error::other("invalid pairing file"))?;
    let tcp = TcpListener::bind(("0.0.0.0", PORT))?;
    // A pairing handshake must never stall the active pen stream.
    let (incoming, peers) = std::sync::mpsc::sync_channel(3);
    thread::spawn(move || {
        for socket in tcp.incoming().flatten() {
            if let Ok(peer) = socket.peer_addr() {
                if let Ok(mut link) = Link::connect(socket, &key, false) {
                    let Ok(intro) = link.receive() else { continue };
                    if intro[12] != tablet_link::IDENTIFY {
                        continue;
                    }
                    let id = u64::from_le_bytes(intro[..8].try_into().unwrap());
                    if incoming
                        .send(Host {
                            id,
                            control: false,
                            port: Transport::Wifi(peer.ip(), link),
                        })
                        .is_err()
                    {
                        break;
                    }
                }
            }
        }
    });
    let udp = UdpSocket::bind(("0.0.0.0", PORT))?;
    thread::spawn(move || {
        let mut data = [0; 64];
        while let Ok((n, peer)) = udp.recv_from(&mut data) {
            if &data[..n] == HELLO {
                let _ = udp.send_to(FOUND, peer);
            }
        }
    });
    let (tx, rx) = std::sync::mpsc::sync_channel(512);
    thread::spawn(move || {
        if let Err(e) = pen::capture(tx) {
            eprintln!("pen: {e}");
        }
    });
    let mut commands = OpenOptions::new()
        .read(true)
        .write(true)
        .custom_flags(libc::O_NONBLOCK)
        .open("clear")?;
    let mut pcs = Computers::default();
    let mut usb = None;
    let mut request = Vec::new();
    let mut next = Instant::now();
    let mut tick = Instant::now();
    let mut status = String::new();
    let mut control_mode = false;
    let mut turn = 1;
    let mut latest_view = tablet_link::View::default().report();
    latest_view[13] = turn;
    loop {
        if Instant::now() >= next {
            next = Instant::now() + Duration::from_millis(100);
            if let Some(view) = pcs.refresh(Instant::now(), &mut request) {
                let mut cmd = [b'V'; 17];
                cmd[1..].copy_from_slice(&view);
                let _ = commands.write_all(&cmd);
            }
            if !pcs
                .hosts
                .iter()
                .any(|h| matches!(h.port, Transport::Usb(_)))
            {
                if usb.is_none() {
                    usb = serial().ok()
                }
                if let Some(port) = usb.as_mut() {
                    let mut buf = [0; 64];
                    match port.read(&mut buf) {
                        Ok(0) => {
                            usb = None;
                            request.clear();
                        }
                        Ok(n) => {
                            request.extend_from_slice(&buf[..n]);
                            if request.ends_with(HELLO) && request.len() >= 8 + HELLO.len() {
                                let end = request.len() - HELLO.len();
                                let id =
                                    u64::from_le_bytes(request[end - 8..end].try_into().unwrap());
                                if port
                                    .write_all(FOUND)
                                    .and_then(|_| port.write_all(&key))
                                    .is_ok()
                                {
                                    pcs.join(Host {
                                        id,
                                        control: false,
                                        port: Transport::Usb(usb.take().unwrap()),
                                    });
                                }
                                request.clear();
                            }
                            if request.len() > 64 {
                                request.clear();
                            }
                        }
                        Err(e) if e.kind() == io::ErrorKind::WouldBlock => (),
                        Err(_) => {
                            usb = None;
                            request.clear();
                        }
                    }
                }
            }
            while let Ok(peer) = peers.try_recv() {
                pcs.join(peer);
            }
            let mode = pcs.control_mode();
            if mode != control_mode && commands.write_all(if mode { b"H" } else { b"T" }).is_ok() {
                control_mode = mode;
            }
            let current = pcs.status();
            if current != status {
                if let Some(active) = pcs.hosts.iter_mut().find(|h| Some(h.id) == pcs.selected) {
                    let _ = active.port.send(&latest_view);
                }
                fs::write("status.new", &current)?;
                fs::rename("status.new", "status")?;
                status = current;
            }
        }
        let event = match rx.recv_timeout(Duration::from_millis(25)) {
            Ok(r) => Some(r),
            Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => break,
            Err(_) => None,
        };
        if let Some(r) = event {
            if r[12] == SWITCH {
                if let Some(h) = pcs.hosts.get(r[0] as usize) {
                    pcs.select(h.id);
                }
                next = Instant::now();
                continue;
            }
            if r[12] == 2 {
                turn = r[0];
            } else if r[12] == tablet_link::VIEW {
                latest_view = r;
            }
            if let Some(i) = pcs.hosts.iter().position(|h| Some(h.id) == pcs.selected) {
                if pcs.hosts[i].port.send(&r).is_err() {
                    pcs.hosts.remove(i);
                }
            }
        }
        // Only state heartbeats are periodic. Never replay a shortcut or a pen-down.
        if tick.elapsed() >= Duration::from_millis(200) {
            tick = Instant::now();
            pcs.hosts.retain_mut(|host| {
                let kind = if Some(host.id) == pcs.selected {
                    HEARTBEAT
                } else {
                    STANDBY
                };
                host.port.send(&control(kind, turn)).is_ok()
            });
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    fn wifi(id: u64) -> (Host, Link) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let client = thread::spawn(move || {
            Link::connect(std::net::TcpStream::connect(addr).unwrap(), &[7; 32], true).unwrap()
        });
        let link = Link::connect(listener.accept().unwrap().0, &[7; 32], false).unwrap();
        (
            Host {
                id,
                control: false,
                port: Transport::Wifi(addr.ip(), link),
            },
            client.join().unwrap(),
        )
    }
    fn wired(id: u64) -> Host {
        Host {
            id,
            control: false,
            port: Transport::Usb(File::open("/dev/null").unwrap()),
        }
    }
    #[test]
    fn usb_takes_over_only_matching_computer() {
        let mut pcs = Computers::default();
        let (one, _client) = wifi(10);
        pcs.join(one);
        pcs.join(wired(20));
        assert_eq!(pcs.selected, Some(10));
        assert!(pcs.status().ends_with("USB"));
        pcs.hosts.pop();
        pcs.join(wired(10));
        assert_eq!(pcs.hosts.len(), 1);
        assert!(pcs.status().starts_with("USB"));
    }
    #[test]
    fn only_selected_computer_can_change_view() {
        let mut pcs = Computers::default();
        let (one, mut client) = wifi(1);
        let (two, mut other) = wifi(2);
        pcs.join(one);
        pcs.join(two);
        let mut serial = Vec::new();
        let frame = tablet_link::View {
            scale: 2.,
            x: -50.,
            y: 100.,
        }
        .report();
        other.send(&frame).unwrap();
        thread::sleep(Duration::from_millis(10));
        assert_eq!(pcs.refresh(Instant::now(), &mut serial), None);
        client.send(&frame).unwrap();
        for _ in 0..50 {
            if let Some(r) = pcs.refresh(Instant::now(), &mut serial) {
                assert_eq!(r, frame);
                return;
            }
            thread::sleep(Duration::from_millis(2));
        }
        panic!("no active client view");
    }
    #[test]
    fn ink_follows_selected_host_and_recovers_on_disconnect() {
        let mut pcs = Computers::default();
        let (one, _client) = wifi(1);
        let (two, mut other) = wifi(2);
        pcs.join(one);
        pcs.join(two);
        other.send(&control(tablet_link::CONTROL_MODE, 1)).unwrap();
        let mut serial = Vec::new();
        for _ in 0..50 {
            pcs.refresh(Instant::now(), &mut serial);
            if pcs.hosts[1].control {
                break;
            }
            thread::sleep(Duration::from_millis(2));
        }
        assert!(!pcs.control_mode());
        pcs.select(2);
        assert!(pcs.control_mode());
        pcs.hosts.pop();
        assert!(!pcs.control_mode());
    }
    #[test]
    fn switching_releases_previous_host() {
        let mut pcs = Computers::default();
        let (one, mut client) = wifi(1);
        let (two, mut other) = wifi(2);
        pcs.join(one);
        pcs.join(two);
        pcs.select(2);
        assert_eq!(client.receive().unwrap()[12], STANDBY);
        pcs.select(1);
        assert_eq!(other.receive().unwrap()[12], STANDBY);
        assert_eq!(pcs.selected, Some(1));
    }
    #[test]
    fn cable_handoff_preserves_selection() {
        let mut pcs = Computers::default();
        let (one, _a) = wifi(1);
        let (two, _b) = wifi(2);
        pcs.join(one);
        pcs.join(two);
        pcs.hosts.remove(0);
        let _ = pcs.refresh(Instant::now(), &mut Vec::new());
        pcs.join(wired(1));
        assert_eq!(pcs.selected, Some(1));
        assert!(pcs.status().starts_with("USB"));
    }
}
