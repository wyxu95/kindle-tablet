use std::io::{self, Read, Write};
use std::net::TcpStream;
use std::time::Duration;

pub const PORT: u16 = 39861;
pub const HELLO: &[u8] = b"KindleTablet/1?";
pub const FOUND: &[u8] = b"KindleTablet/1!";
pub const SIZE: usize = 16;
pub type Report = [u8; SIZE];
// Bytes 12..14 are zero in all pen reports.
pub const CLEAR_CANVAS: Report = {
    let mut report = [0; SIZE];
    report[12] = 1;
    report
};

pub const IDENTIFY: u8 = 7;
pub const ACTION: u8 = 3;
pub const STANDBY: u8 = 4;
pub const HEARTBEAT: u8 = 5;
pub const SWITCH: u8 = 6;
pub fn control(kind: u8, action: u8) -> Report {
    let mut r = [0; SIZE];
    r[12] = kind;
    r[0] = action;
    r
}

pub struct Link(TcpStream, snow::TransportState);

impl Link {
    pub fn connect(mut socket: TcpStream, key: &[u8; 32], client: bool) -> io::Result<Self> {
        socket.set_nodelay(true)?;
        socket.set_read_timeout(Some(Duration::from_millis(750)))?;
        socket.set_write_timeout(Some(Duration::from_millis(250)))?;
        let builder = snow::Builder::new("Noise_NNpsk0_25519_ChaChaPoly_BLAKE2s".parse().unwrap())
            .psk(0, key)
            .unwrap();
        let mut state = if client {
            builder.build_initiator()
        } else {
            builder.build_responder()
        }
        .map_err(io::Error::other)?;
        let mut msg = [0; 48];
        for send in [client, !client] {
            if send {
                let n = state
                    .write_message(&[], &mut msg)
                    .map_err(io::Error::other)?;
                socket.write_all(&msg[..n])?;
            } else {
                socket.read_exact(&mut msg)?;
                state
                    .read_message(&msg, &mut [])
                    .map_err(io::Error::other)?;
            }
        }
        Ok(Self(
            socket,
            state.into_transport_mode().map_err(io::Error::other)?,
        ))
    }

    #[cfg(unix)]
    pub fn try_receive(&mut self) -> io::Result<Option<Report>> {
        use std::os::fd::AsRawFd;
        let mut buf = [0u8; SIZE + 16];
        let n = unsafe {
            libc::recv(
                self.0.as_raw_fd(),
                buf.as_mut_ptr().cast(),
                buf.len(),
                libc::MSG_PEEK | libc::MSG_DONTWAIT,
            )
        };
        if n < 0 {
            let e = io::Error::last_os_error();
            return if e.kind() == io::ErrorKind::WouldBlock {
                Ok(None)
            } else {
                Err(e)
            };
        }
        if n == 0 {
            return Err(io::ErrorKind::UnexpectedEof.into());
        }
        if n as usize == buf.len() {
            self.receive().map(Some)
        } else {
            Ok(None)
        }
    }
    pub fn send(&mut self, frame: &Report) -> io::Result<()> {
        let mut encrypted = [0; SIZE + 16];
        self.1
            .write_message(frame, &mut encrypted)
            .map_err(io::Error::other)?;
        self.0.write_all(&encrypted)
    }

    pub fn receive(&mut self) -> io::Result<Report> {
        let mut encrypted = [0; SIZE + 16];
        self.0.read_exact(&mut encrypted)?;
        let mut frame = [0; SIZE];
        self.1
            .read_message(&encrypted, &mut frame)
            .map_err(io::Error::other)?;
        Ok(frame)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[cfg(unix)]
    #[test]
    fn closing_desktop_releases_tablet() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let desktop = std::thread::spawn(move || {
            Link::connect(TcpStream::connect(addr).unwrap(), &[5; 32], true).unwrap()
        });
        let mut server = Link::connect(listener.accept().unwrap().0, &[5; 32], false).unwrap();
        let mut client = desktop.join().unwrap();
        assert_eq!(server.try_receive().unwrap(), None);
        client.send(&View::default().report()).unwrap();
        assert_eq!(server.receive().unwrap(), View::default().report());
        drop(client);
        for _ in 0..50 {
            if server.try_receive().is_err() {
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        panic!("desktop FIN not detected");
    }
    #[test]
    fn only_paired_clients_receive_reports() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let server = std::thread::spawn(move || {
            for paired in [false, true] {
                let result = Link::connect(listener.accept().unwrap().0, &[1; 32], false);
                assert_eq!(result.is_ok(), paired);
                if let Ok(mut link) = result {
                    link.send(&[42; SIZE]).unwrap();
                }
            }
        });
        assert!(Link::connect(TcpStream::connect(addr).unwrap(), &[2; 32], true).is_err());
        let mut link = Link::connect(TcpStream::connect(addr).unwrap(), &[1; 32], true).unwrap();
        assert_eq!(link.receive().unwrap(), [42; SIZE]);
        server.join().unwrap();
    }
}

pub const VIEW: u8 = 8;
pub const CONTROL_MODE: u8 = 9;
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct View {
    pub scale: f32,
    pub x: f32,
    pub y: f32,
}
impl Default for View {
    fn default() -> Self {
        Self {
            scale: 1.,
            x: 0.,
            y: 0.,
        }
    }
}
impl View {
    pub fn moved(self, from: [f32; 2], to: [f32; 2], ratio: f32) -> Self {
        let scale = (self.scale * ratio).clamp(0.25, 8.);
        let k = scale / self.scale;
        Self {
            scale,
            x: to[0] + (self.x - from[0]) * k,
            y: to[1] + (self.y - from[1]) * k,
        }
    }
    pub fn report(self) -> Report {
        let mut r = control(VIEW, 0);
        r[0..4].copy_from_slice(&self.scale.to_le_bytes());
        r[4..8].copy_from_slice(&self.x.to_le_bytes());
        r[8..12].copy_from_slice(&self.y.to_le_bytes());
        r
    }
    pub fn decode(r: Report) -> Option<Self> {
        let x = |i: usize| f32::from_le_bytes(r[i..i + 4].try_into().unwrap());
        let v = Self {
            scale: x(0),
            x: x(4),
            y: x(8),
        };
        (r[12] == VIEW && (0.25..=8.).contains(&v.scale) && v.x.abs() < 1e6 && v.y.abs() < 1e6)
            .then_some(v)
    }
}
#[test]
fn off_center_pinch_and_drag_preserve_the_anchor() {
    let start = View {
        scale: 1.75,
        x: -100.,
        y: 60.,
    };
    let from = [375., 1500.];
    let to = [412., 1376.];
    for ratio in [0.01, 0.8, 1., 2., 50.] {
        let v = start.moved(from, to, ratio);
        assert!(((from[0] - start.x) / start.scale * v.scale + v.x - to[0]).abs() < 0.001);
        assert!(((from[1] - start.y) / start.scale * v.scale + v.y - to[1]).abs() < 0.001);
        assert_eq!(View::decode(v.report()), Some(v));
    }
}
