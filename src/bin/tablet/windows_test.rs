use super::*;
use std::ptr::{null, null_mut};
use windows_sys::Win32::{
    Foundation::POINT,
    UI::{
        Input::Pointer::{GetPointerPenInfo, POINTER_PEN_INFO},
        WindowsAndMessaging::*,
    },
};

#[test]
#[ignore = "requires an interactive Windows desktop"]
fn windows_ink_roundtrip() {
    unsafe {
        SetProcessDPIAware();
        let class: Vec<u16> = "BUTTON\0".encode_utf16().collect();
        let title: Vec<u16> = "Kindle Tablet - Windows Ink test\0"
            .encode_utf16()
            .collect();
        let win = CreateWindowExW(
            WS_EX_TOPMOST,
            class.as_ptr(),
            title.as_ptr(),
            WS_POPUP | WS_VISIBLE,
            100,
            100,
            460,
            200,
            null_mut(),
            null_mut(),
            null_mut(),
            null(),
        );
        assert!(!win.is_null(), "{}", io::Error::last_os_error());
        let mut output = platform::Output::new(300, 100, 4095).unwrap();
        output.target([160, 150, 301, 101]);
        let mut received = vec![];
        for eraser in [false, true] {
            for (i, (in_range, touch, pressure)) in [
                (true, false, 0),
                (true, true, 1024),
                (true, true, 3072),
                (true, false, 0),
                (false, false, 0),
            ]
            .into_iter()
            .enumerate()
            {
                let x = 40 + i as i32 * 40;
                assert_eq!(WindowFromPoint(POINT { x: 160 + x, y: 200 }), win);
                output
                    .push(PenState {
                        x,
                        y: 50,
                        tool_pen: in_range && !eraser,
                        eraser: in_range && eraser,
                        touch,
                        pressure,
                        tilt_x: 1500,
                        tilt_y: -1200,
                        ..Default::default()
                    })
                    .unwrap_or_else(|e| panic!("frame {i}: {e}"));
                let until = Instant::now() + Duration::from_millis(45);
                while Instant::now() < until {
                    let mut msg = MSG::default();
                    while PeekMessageW(&mut msg, win, 0, 0, PM_REMOVE) != 0 {
                        if matches!(
                            msg.message,
                            WM_POINTERDOWN | WM_POINTERUPDATE | WM_POINTERUP
                        ) {
                            let mut info = POINTER_PEN_INFO::default();
                            if GetPointerPenInfo((msg.wParam & 0xffff) as u32, &mut info) != 0 {
                                received.push((
                                    msg.message,
                                    info.pressure,
                                    info.penFlags,
                                    info.tiltX,
                                    info.tiltY,
                                ));
                            }
                        }
                        DispatchMessageW(&msg);
                    }
                    thread::sleep(Duration::from_millis(1));
                }
            }
        }
        DestroyWindow(win);
        println!("received: {received:?}");
        assert!(received
            .iter()
            .any(|&(m, p, _, _, _)| m == WM_POINTERDOWN && p == 256));
        assert!(received
            .iter()
            .any(|&(m, p, _, x, y)| m == WM_POINTERUPDATE && p == 768 && x == 15 && y == -12));
        assert!(received
            .iter()
            .any(|&(_, _, f, _, _)| f & PEN_FLAG_ERASER != 0));
        assert!(received
            .iter()
            .any(|&(m, p, _, _, _)| m == WM_POINTERUP && p == 0));
    }
}
