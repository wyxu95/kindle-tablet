use crate::PenState;
use std::io;
use windows_sys::Win32::Foundation::POINT;
use windows_sys::Win32::UI::Controls::{
    CreateSyntheticPointerDevice, DestroySyntheticPointerDevice, HSYNTHETICPOINTERDEVICE,
    POINTER_FEEDBACK_NONE, POINTER_TYPE_INFO,
};
use windows_sys::Win32::UI::Input::Pointer::{
    InjectSyntheticPointerInput, POINTER_FLAG_DOWN, POINTER_FLAG_INCONTACT, POINTER_FLAG_INRANGE,
    POINTER_FLAG_PRIMARY, POINTER_FLAG_UP, POINTER_FLAG_UPDATE, POINTER_PEN_INFO,
};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    GetSystemMetrics, PEN_FLAG_BARREL, PEN_FLAG_ERASER, PEN_FLAG_INVERTED, PEN_MASK_PRESSURE,
    PEN_MASK_TILT_X, PEN_MASK_TILT_Y, PT_PEN, SM_CXVIRTUALSCREEN, SM_CYVIRTUALSCREEN,
    SM_XVIRTUALSCREEN, SM_YVIRTUALSCREEN,
};

pub struct Output {
    device: HSYNTHETICPOINTERDEVICE,
    max_x: i32,
    max_y: i32,
    max_pressure: i32,
    screen_x: i32,
    screen_y: i32,
    screen_w: i32,
    screen_h: i32,
    was_in_range: bool,
    was_touching: bool,
    last: PenState,
}

impl Output {
    pub fn new(max_x: i32, max_y: i32, max_pressure: i32) -> io::Result<Self> {
        let device = unsafe { CreateSyntheticPointerDevice(PT_PEN, 1, POINTER_FEEDBACK_NONE) };
        if device.is_null() {
            return Err(io::Error::last_os_error());
        }
        let (screen_x, screen_y, screen_w, screen_h) = unsafe {
            (
                GetSystemMetrics(SM_XVIRTUALSCREEN),
                GetSystemMetrics(SM_YVIRTUALSCREEN),
                GetSystemMetrics(SM_CXVIRTUALSCREEN),
                GetSystemMetrics(SM_CYVIRTUALSCREEN),
            )
        };
        if screen_w <= 0 || screen_h <= 0 {
            unsafe { DestroySyntheticPointerDevice(device) };
            return Err(io::Error::other(
                "Windows reported an empty virtual desktop",
            ));
        }
        Ok(Self {
            device,
            max_x,
            max_y,
            max_pressure,
            screen_x,
            screen_y,
            screen_w,
            screen_h,
            was_in_range: false,
            was_touching: false,
            last: PenState::default(),
        })
    }

    pub fn push(&mut self, state: PenState) -> io::Result<()> {
        let in_range = state.in_range();
        if !in_range && !self.was_in_range {
            self.last = state;
            return Ok(());
        }
        let flags = if in_range && state.touch && !self.was_touching {
            POINTER_FLAG_DOWN | POINTER_FLAG_INRANGE | POINTER_FLAG_INCONTACT | POINTER_FLAG_PRIMARY
        } else if in_range && state.touch {
            POINTER_FLAG_UPDATE
                | POINTER_FLAG_INRANGE
                | POINTER_FLAG_INCONTACT
                | POINTER_FLAG_PRIMARY
        } else if in_range && self.was_touching {
            POINTER_FLAG_UP | POINTER_FLAG_INRANGE | POINTER_FLAG_PRIMARY
        } else if in_range {
            POINTER_FLAG_UPDATE | POINTER_FLAG_INRANGE | POINTER_FLAG_PRIMARY
        } else if self.was_touching {
            POINTER_FLAG_UP | POINTER_FLAG_PRIMARY
        } else {
            POINTER_FLAG_UPDATE | POINTER_FLAG_PRIMARY
        };

        let point = POINT {
            x: self.screen_x + scale(state.x, self.max_x, self.screen_w - 1),
            y: self.screen_y + scale(state.y, self.max_y, self.screen_h - 1),
        };
        let mut pen = POINTER_PEN_INFO::default();
        pen.pointerInfo.pointerType = PT_PEN;
        pen.pointerInfo.pointerId = 1;
        pen.pointerInfo.pointerFlags = flags;
        pen.pointerInfo.ptPixelLocation = point;
        pen.pointerInfo.ptPixelLocationRaw = point;
        pen.penMask = PEN_MASK_PRESSURE | PEN_MASK_TILT_X | PEN_MASK_TILT_Y;
        pen.pressure = scale(state.pressure, self.max_pressure, 1024) as u32;
        pen.tiltX = (state.tilt_x / 100).clamp(-90, 90);
        pen.tiltY = (state.tilt_y / 100).clamp(-90, 90);
        if state.stylus1 {
            pen.penFlags |= PEN_FLAG_BARREL;
        }
        if state.eraser {
            pen.penFlags |= PEN_FLAG_INVERTED;
            if state.touch {
                pen.penFlags |= PEN_FLAG_ERASER;
            }
        }
        let info = POINTER_TYPE_INFO {
            r#type: PT_PEN,
            Anonymous: windows_sys::Win32::UI::Controls::POINTER_TYPE_INFO_0 { penInfo: pen },
        };
        if unsafe { InjectSyntheticPointerInput(self.device, &info, 1) } == 0 {
            return Err(io::Error::last_os_error());
        }
        self.was_in_range = in_range;
        self.was_touching = state.touch;
        self.last = state;
        Ok(())
    }
}

impl Drop for Output {
    fn drop(&mut self) {
        if self.was_in_range {
            let mut released = self.last;
            released.tool_pen = false;
            released.eraser = false;
            released.touch = false;
            let _ = self.push(released);
        }
        unsafe { DestroySyntheticPointerDevice(self.device) };
    }
}

fn scale(value: i32, source_max: i32, target_max: i32) -> i32 {
    (value.clamp(0, source_max) as i64 * target_max as i64 / source_max as i64) as i32
}

pub fn displays() -> Vec<[i32; 4]> {
    use windows_sys::Win32::{
        Foundation::RECT,
        Graphics::Gdi::{EnumDisplayMonitors, HDC, HMONITOR},
    };
    unsafe extern "system" fn collect(_: HMONITOR, _: HDC, rect: *mut RECT, data: isize) -> i32 {
        let r = *rect;
        let screens = &mut *(data as *mut Vec<[i32; 4]>);
        screens.push([r.left, r.top, r.right - r.left, r.bottom - r.top]);
        1
    }
    let mut screens: Vec<[i32; 4]> = Vec::new();
    unsafe {
        EnumDisplayMonitors(
            std::ptr::null_mut(),
            std::ptr::null(),
            Some(collect),
            &mut screens as *mut _ as isize,
        );
    }
    if screens.is_empty() {
        use windows_sys::Win32::UI::WindowsAndMessaging::{SM_CXSCREEN, SM_CYSCREEN};
        unsafe {
            screens.push([
                0,
                0,
                GetSystemMetrics(SM_CXSCREEN),
                GetSystemMetrics(SM_CYSCREEN),
            ]);
        }
    }
    screens.sort_by_key(|r| (r[0] != 0 || r[1] != 0, r[0], r[1]));
    screens
}
impl Output {
    pub fn target(&mut self, [x, y, w, h]: [i32; 4]) {
        self.screen_x = x;
        self.screen_y = y;
        self.screen_w = w;
        self.screen_h = h;
    }
}
pub fn foreground() -> Option<String> {
    use windows_sys::Win32::{
        Foundation::CloseHandle,
        System::Threading::{
            OpenProcess, QueryFullProcessImageNameW, PROCESS_QUERY_LIMITED_INFORMATION,
        },
        UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId},
    };
    unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(GetForegroundWindow(), &mut pid);
        let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if process.is_null() {
            return None;
        }
        let mut path = [0u16; 1024];
        let mut len = path.len() as u32;
        let ok = QueryFullProcessImageNameW(process, 0, path.as_mut_ptr(), &mut len);
        CloseHandle(process);
        if ok == 0 {
            return None;
        }
        String::from_utf16_lossy(&path[..len as usize])
            .rsplit('\\')
            .next()
            .map(str::to_lowercase)
    }
}

pub fn cursor() -> Option<[i32; 2]> {
    use windows_sys::Win32::UI::WindowsAndMessaging::GetCursorPos;
    let mut p = POINT::default();
    (unsafe { GetCursorPos(&mut p) } != 0).then_some([p.x, p.y])
}
