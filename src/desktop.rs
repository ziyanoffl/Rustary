use super::*;
use integration::class;
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};
pub const BAR_OPEN: u32 = WM_APP + 2;
pub const FIRST: usize = 1000;
const CHARS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";

unsafe fn file_list(front: HWND) -> bool {
    if class(front) != "CabinetWClass" {
        return false;
    }
    let mut info = GUITHREADINFO {
        cbSize: std::mem::size_of::<GUITHREADINFO>() as _,
        ..Default::default()
    };
    if GetGUIThreadInfo(0, &mut info) == 0 || info.flags != 0 {
        return false;
    }
    let focus = info.hwndFocus;
    if GetAncestor(focus, GA_ROOT) != front
        || !matches!(class(focus).as_str(), "DirectUIHWND" | "SysListView32")
    {
        return false;
    }
    let mut p = focus;
    while !p.is_null() && p != front {
        if class(p) == "SHELLDLL_DefView" {
            return true;
        }
        p = GetParent(p);
    }
    false
}
pub struct Desk {
    main: HWND,
    pub bar: HWND,
    pub input: HWND,
    pub dialog: HWND,
    keys: bool,
    prev: HWND,
    last_dialog: HWND,
    explorer: HWND,
    pending: Option<(HWND, mpsc::Receiver<PathBuf>, Instant)>,
}
unsafe extern "system" fn bar_proc(h: HWND, m: u32, w: usize, l: isize) -> isize {
    match m {
        WM_COMMAND if w >> 16 == EN_CHANGE as usize => {
            let owner = GetWindowLongPtrW(h, GWLP_USERDATA) as HWND;
            if !owner.is_null() && GetWindowTextLengthW(l as HWND) > 0 {
                PostMessageW(owner, BAR_OPEN, 0, 0);
            }
            0
        }
        WM_CTLCOLOREDIT | WM_CTLCOLORSTATIC => dark(w as _),
        WM_CLOSE => {
            ShowWindow(h, SW_HIDE);
            0
        }
        _ => DefWindowProcW(h, m, w, l),
    }
}
pub unsafe fn dark(dc: HDC) -> isize {
    SetTextColor(dc, 0xF8F0E6);
    SetBkColor(dc, 0x302720);
    SetDCBrushColor(dc, 0x302720);
    GetStockObject(DC_BRUSH) as _
}
impl Desk {
    pub unsafe fn new(main: HWND, instance: HINSTANCE) -> Self {
        let name = wide("RustaryFolderBar");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(bar_proc),
            hInstance: instance,
            lpszClassName: name.as_ptr(),
            hbrBackground: CreateSolidBrush(0x302720),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            ..Default::default()
        };
        RegisterClassW(&wc);
        let bar = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            name.as_ptr(),
            wide("Rustary folder search").as_ptr(),
            WS_POPUP,
            0,
            0,
            500,
            38,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        SetWindowLongPtrW(bar, GWLP_USERDATA, main as _);
        let label = CreateWindowExW(
            0,
            wide("STATIC").as_ptr(),
            wide("Rustary   /   Search").as_ptr(),
            WS_CHILD | WS_VISIBLE,
            12,
            10,
            132,
            23,
            bar,
            null_mut(),
            instance,
            null(),
        );
        let input = CreateWindowExW(
            0,
            wide("EDIT").as_ptr(),
            null(),
            WS_CHILD | WS_VISIBLE | ES_AUTOHSCROLL as u32,
            154,
            10,
            320,
            24,
            bar,
            null_mut(),
            instance,
            null(),
        );
        for c in [label, input] {
            SendMessageW(c, WM_SETFONT, GetStockObject(DEFAULT_GUI_FONT) as _, 1);
        }
        SendMessageW(
            input,
            0x1501,
            1,
            wide("Type a folder or file name...").as_ptr() as _,
        );
        Self {
            main,
            bar,
            input,
            keys: false,
            dialog: null_mut(),
            prev: null_mut(),
            last_dialog: null_mut(),
            explorer: null_mut(),
            pending: None,
        }
    }
    pub unsafe fn keys(&mut self, on: bool) {
        if self.keys == on {
            return;
        }
        self.keys = on;
        for (i, &key) in CHARS.iter().enumerate() {
            let id = (FIRST + i) as i32;
            if on {
                RegisterHotKey(self.main, id, MOD_NOREPEAT, key as u32);
            } else {
                UnregisterHotKey(self.main, id);
            }
        }
    }
    pub unsafe fn letter(&mut self, id: usize) -> Option<String> {
        self.keys(false);
        if !file_list(GetForegroundWindow()) {
            return None;
        }
        Some(
            (*CHARS.get(id.checked_sub(FIRST)?)? as char)
                .to_ascii_lowercase()
                .to_string(),
        )
    }
    pub unsafe fn tick(&mut self) {
        let f = GetForegroundWindow();
        self.keys(file_list(f));
        if matches!(
            class(f).as_str(),
            "MultitaskingViewFrame" | "TaskSwitcherWnd"
        ) {
            return;
        }
        if f == self.bar {
            return;
        }
        if f.is_null() {
            return;
        }
        if f != self.prev
            || (self.dialog.is_null() && class(f) == "#32770" && Target::detect(f).is_some())
        {
            let t = Target::detect(f);
            self.pending = None;
            self.dialog = null_mut();
            if t.is_some_and(|v| v.dialog) {
                self.dialog = f;
                if self.last_dialog == f && !self.explorer.is_null() && self.prev == self.explorer {
                    self.pending = Some((
                        f,
                        integration::current_folder(self.explorer),
                        Instant::now(),
                    ));
                }
                self.last_dialog = f;
                self.explorer = null_mut();
            } else if t.is_some() && (self.prev == self.last_dialog || self.prev == self.explorer) {
                self.explorer = f;
            } else if !f.is_null() {
                self.explorer = null_mut();
                self.last_dialog = null_mut();
            }
            self.prev = f;
            if self.dialog.is_null() {
                ShowWindow(self.bar, SW_HIDE);
            }
        }
        if self.dialog.is_null() || f != self.dialog {
            return;
        }
        if let Some((dest, rx, time)) = &self.pending {
            if let Ok(path) = rx.try_recv() {
                if *dest == GetForegroundWindow() && path.is_dir() {
                    if let Some(t) = Target::detect(*dest) {
                        if t.dialog {
                            t.go(&path);
                        }
                    }
                }
                self.pending = None;
            } else if time.elapsed() > Duration::from_secs(4) {
                self.pending = None;
            }
        }
        let mut r = RECT::default();
        if GetWindowRect(f, &mut r) == 0 || IsIconic(f) != 0 {
            return;
        }
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as _,
            ..Default::default()
        };
        if GetMonitorInfoW(MonitorFromWindow(f, MONITOR_DEFAULTTONEAREST), &mut mi) == 0 {
            return;
        }
        let width = (r.right - r.left - 16)
            .max(300)
            .min(mi.rcWork.right - mi.rcWork.left);
        let x = (r.left + 8).clamp(mi.rcWork.left, mi.rcWork.right - width);
        let y = if r.bottom + 38 <= mi.rcWork.bottom {
            r.bottom
        } else {
            (r.top - 38).max(mi.rcWork.top)
        };
        let mut prev = RECT::default();
        GetWindowRect(self.bar, &mut prev);
        if IsWindowVisible(self.bar) == 0
            || (prev.left, prev.top, prev.right - prev.left) != (x, y, width)
        {
            MoveWindow(self.input, 154, 10, width - 166, 23, 1);
            SetWindowPos(
                self.bar,
                HWND_TOPMOST,
                x,
                y,
                width,
                38,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
    }
}
