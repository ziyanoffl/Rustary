use super::*;

pub unsafe extern "system" fn hint(
    h: HWND,
    m: u32,
    w: usize,
    l: isize,
    _: usize,
    _: usize,
) -> isize {
    use windows_sys::Win32::UI::Shell::DefSubclassProc;
    let value = DefSubclassProc(h, m, w, l);
    if m == WM_PAINT && GetWindowTextLengthW(h) == 0 {
        let dc = GetDC(h);
        let old = SelectObject(dc, SendMessageW(h, WM_GETFONT, 0, 0) as _);
        let mut r = RECT::default();
        GetClientRect(h, &mut r);
        r.left = 4;
        SetBkMode(dc, TRANSPARENT as _);
        SetTextColor(dc, 0xB4A594);
        DrawTextW(
            dc,
            wide("Search apps, files and folders").as_ptr(),
            -1,
            &mut r,
            DT_SINGLELINE | DT_END_ELLIPSIS,
        );
        SelectObject(dc, old);
        ReleaseDC(h, dc);
    }
    value
}

#[derive(Clone, Copy)]
pub struct Position {
    left: i32,
    edge: i32,
    width: i32,
    up: bool,
    rows: i32,
}
impl Position {
    pub unsafe fn at(front: HWND, up: bool) -> Self {
        let mut monitor = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as _,
            ..Default::default()
        };
        let mut cursor = POINT::default();
        GetCursorPos(&mut cursor);
        let screen = if up {
            MonitorFromWindow(front, MONITOR_DEFAULTTONEAREST)
        } else {
            MonitorFromPoint(cursor, MONITOR_DEFAULTTONEAREST)
        };
        if GetMonitorInfoW(screen, &mut monitor) == 0 {
            monitor.rcWork = RECT {
                left: 0,
                top: 0,
                right: 1024,
                bottom: 720,
            };
        }
        let work = monitor.rcWork;
        let mut region = work;
        if up {
            let mut r = RECT::default();
            if GetWindowRect(front, &mut r) != 0 {
                let mut clipped = RECT::default();
                if IntersectRect(&mut clipped, &r, &work) != 0 {
                    region = clipped;
                }
            }
        }
        let width = (region.right - region.left - 40)
            .clamp(380, 648)
            .min((work.right - work.left - 8).max(1));
        let left = ((region.left + region.right - width) / 2)
            .clamp(work.left, (work.right - width).max(work.left));
        let edge = if up {
            (region.bottom - 24).max(work.top + 190).min(work.bottom)
        } else {
            work.top + ((work.bottom - work.top) / 4).min(280)
        };
        let available = if up {
            edge - work.top
        } else {
            work.bottom - edge
        };
        Self {
            left,
            edge,
            width,
            up,
            rows: ((available - 150) / 58).clamp(1, 6),
        }
    }
    pub fn geometry(self, expand: bool, count: usize) -> (i32, i32) {
        let height = if expand {
            136 + 58 * (count.min(self.rows as usize) as i32)
        } else {
            64
        };
        (
            if self.up {
                self.edge - height
            } else {
                self.edge
            },
            height,
        )
    }
    pub unsafe fn apply(self, h: HWND, expand: bool, count: usize) {
        let (top, height) = self.geometry(expand, count);
        let mut old = RECT::default();
        GetWindowRect(h, &mut old);
        let changed = SetWindowLongPtrW(h, GWLP_USERDATA, self.up as isize) != self.up as isize;
        if (
            old.left,
            old.top,
            old.right - old.left,
            old.bottom - old.top,
        ) != (self.left, top, self.width, height)
        {
            SetWindowPos(
                h,
                null_mut(),
                self.left,
                top,
                self.width,
                height,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
        if changed {
            layout(h, self.width, height);
        }
    }
}
pub unsafe fn layout(h: HWND, width: i32, height: i32) {
    let up = GetWindowLongPtrW(h, GWLP_USERDATA) != 0;
    let y = if up { height - 64 } else { 0 };
    let top = if up { 0 } else { 64 };
    let place = |id, x, y, w: i32, ht: i32| {
        let child = GetDlgItem(h, id);
        if !child.is_null() {
            MoveWindow(child, x, y, w.max(1), ht.max(1), 1);
        }
    };
    place(5, 11, y + 18, 43, 30);
    place(1, 59, y + 17, width - 120, 32);
    place(14, width - 54, y + 11, 42, 42);
    for i in 0..4 {
        place(
            10 + i,
            12 + i * 79,
            if height > 64 { top + 4 } else { -100 },
            74,
            30,
        );
    }
    place(
        2,
        10,
        if height > 136 { top + 40 } else { -100 },
        width - 20,
        height - 136,
    );
    place(
        3,
        20,
        if height > 64 { top + height - 89 } else { -100 },
        width - 36,
        23,
    );
}
#[test]
fn anchor_stays_fixed() {
    for up in [true, false] {
        let p = Position {
            left: 0,
            edge: 500,
            width: 640,
            rows: 6,
            up,
        };
        for n in [0, 1, 2, 6, 100] {
            let (y, h) = p.geometry(true, n);
            assert_eq!(if up { y + h } else { y }, 500);
            assert!(h <= 484);
        }
        assert_eq!(p.geometry(false, 0).1, 64);
    }
}
