use std::{
    net::{TcpListener, TcpStream},
    thread,
};
use tablet_link::{Link, Report};

fn frame(n: u32) -> Report {
    let mut r = [0; 16];
    r[..2].copy_from_slice(&((n % 16783) as u16).to_le_bytes());
    r[2..4].copy_from_slice(&((n % 22377) as u16).to_le_bytes());
    r[4..6].copy_from_slice(&((n % 4096) as u16).to_le_bytes());
    r[10] = if n % 480 < 470 { 3 } else { 2 };
    r[14..].copy_from_slice(&(n as u16).to_le_bytes());
    r
}

#[test]
#[ignore = "accelerated 30-minute report volume at 480 Hz"]
fn sustained_reports() {
    const COUNT: u32 = 480 * 60 * 30;
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let sender = thread::spawn(move || {
        let mut link = Link::connect(listener.accept().unwrap().0, &[7; 32], false).unwrap();
        for n in 0..COUNT {
            link.send(&frame(n)).unwrap();
        }
    });
    let mut receiver = Link::connect(TcpStream::connect(addr).unwrap(), &[7; 32], true).unwrap();
    for n in 0..COUNT {
        assert_eq!(receiver.receive().unwrap(), frame(n));
    }
    sender.join().unwrap();
    assert!(receiver.receive().is_err());
}
