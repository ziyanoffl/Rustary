use super::*;
use integration::class;
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};
pub const BAR_OPEN: u32 = WM_APP + 2;
pub const SUGGEST: u32 = WM_APP + 3;
pub const FIRST: usize = 1000;
const CHARS: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789";

unsafe fn file_list(front: HWND, name: &str) -> bool {
    if !matches!(name, "CabinetWClass" | winrust::ROOT) {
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
    if info.hwndActive != front {
        return false;
    }
    if name == winrust::ROOT {
        return winrust::pane(front, focus);
    }
    if focus.is_null() || focus == front {
        return true;
    }
    if GetAncestor(focus, GA_ROOT) != front {
        return false;
    }
    // Explorer can focus the pane itself before any item is selected.
    matches!(
        class(focus).as_str(),
        "DirectUIHWND"
            | "SysListView32"
            | "SHELLDLL_DefView"
            | "ShellTabWindowClass"
            | "DUIViewWndClassName"
    )
}
pub struct Desk {
    main: HWND,
    pub bar: HWND,
    pub input: HWND,
    pub dialog: HWND,
    keys: bool,
    buttons: [HWND; 3],
    locations: Vec<PathBuf>,
    incoming: Option<mpsc::Receiver<rustary::Index>>,
    recent: usize,
    prev: HWND,
    last_dialog: HWND,
    explorer: HWND,
    pending: Option<(HWND, mpsc::Receiver<PathBuf>, Instant)>,
}
unsafe extern "system" fn bar_proc(h: HWND, m: u32, w: usize, l: isize) -> isize {
    match m {
        WM_DRAWITEM if (20..=22).contains(&w) && l != 0 => {
            let d = &*(l as *const windows_sys::Win32::UI::Controls::DRAWITEMSTRUCT);
            let color = if d.itemState & 1 != 0 {
                0x67503a
            } else {
                0x493729
            };
            let brush = CreateSolidBrush(color);
            FillRect(d.hDC, &d.rcItem, brush);
            DeleteObject(brush);
            let mut b = [0u16; 512];
            let n = GetWindowTextW(d.hwndItem, b.as_mut_ptr(), 512);
            let mut r = d.rcItem;
            r.left += 9;
            r.right -= 7;
            SetBkMode(d.hDC, TRANSPARENT as _);
            SetTextColor(d.hDC, 0xFFDEAF);
            DrawTextW(
                d.hDC,
                b.as_ptr(),
                n,
                &mut r,
                DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
            );
            1
        }
        WM_COMMAND if (20..=22).contains(&(w & 65535)) && w >> 16 == 0 => {
            PostMessageW(
                GetWindowLongPtrW(h, GWLP_USERDATA) as HWND,
                SUGGEST,
                w - 20,
                h as _,
            );
            0
        }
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
    SetBkColor(dc, 0x261F1B);
    SetDCBrushColor(dc, 0x261F1B);
    GetStockObject(DC_BRUSH) as _
}
impl Desk {
    pub unsafe fn new(main: HWND, instance: HINSTANCE) -> Self {
        let name = wide("RustaryFolderBar");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(bar_proc),
            hInstance: instance,
            lpszClassName: name.as_ptr(),
            hbrBackground: CreateSolidBrush(0x261F1B),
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
        let buttons = std::array::from_fn(|i| {
            let b = CreateWindowExW(
                0,
                wide("BUTTON").as_ptr(),
                null(),
                WS_CHILD | BS_OWNERDRAW as u32,
                0,
                0,
                1,
                1,
                bar,
                (20 + i) as _,
                instance,
                null(),
            );
            SendMessageW(b, WM_SETFONT, GetStockObject(DEFAULT_GUI_FONT) as _, 1);
            b
        });
        Self {
            buttons,
            locations: Vec::new(),
            incoming: None,
            recent: 0,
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
    pub unsafe fn letter(&mut self, front: HWND, id: usize) -> Option<String> {
        self.keys(false);
        if front != GetForegroundWindow() || !file_list(front, &class(front)) {
            return None;
        }
        // WM_HOTKEY supplies a virtual key, not the character on the pane's layout.
        let vk = *CHARS.get(id.checked_sub(FIRST)?)? as u32;
        let layout = GetKeyboardLayout(GetWindowThreadProcessId(front, null_mut()));
        let mut state = [0; 256];
        state[VK_CAPITAL as usize] = (GetKeyState(VK_CAPITAL as i32) & 1) as u8;
        state[vk as usize] = 128;
        let mut buf = [0u16; 8];
        // Flag 4 leaves the keyboard's dead-key state untouched (Windows 10 1607+).
        let n = ToUnicodeEx(
            vk,
            MapVirtualKeyExW(vk, MAPVK_VK_TO_VSC, layout),
            state.as_ptr(),
            buf.as_mut_ptr(),
            buf.len() as _,
            4,
            layout,
        );
        if n <= 0 {
            return None;
        }
        String::from_utf16(&buf[..n as usize])
            .ok()
            .filter(|s| !s.chars().any(char::is_control))
    }
    pub unsafe fn open_suggestion(&self, i: usize, origin: HWND) -> bool {
        if self.bar != origin
            || IsWindowVisible(self.bar) == 0
            || ![self.dialog, self.bar].contains(&GetForegroundWindow())
        {
            return false;
        }
        let Some(p) = self.locations.get(i) else {
            return false;
        };
        let ok = Target::detect(self.dialog).is_some_and(|t| t.dialog && t.go(p));
        if !ok {
            SetWindowTextW(self.buttons[i], wide("Try again").as_ptr());
        }
        ok
    }
    pub unsafe fn tick(&mut self) {
        let f = GetForegroundWindow();
        let name = class(f);
        self.keys(file_list(f, &name));
        if matches!(name.as_str(), "MultitaskingViewFrame" | "TaskSwitcherWnd") {
            return;
        }
        if f == self.bar {
            return;
        }
        if f.is_null() {
            return;
        }
        if f != self.prev
            || (self.dialog.is_null() && name == "#32770" && Target::detect(f).is_some())
        {
            let t = Target::detect(f);
            if t.is_some_and(|v| !v.dialog) {
                self.recent = f as usize;
            }
            self.pending = None;
            self.dialog = null_mut();
            if t.is_some_and(|v| v.dialog) {
                self.dialog = f;
                self.locations.clear();
                for button in self.buttons {
                    ShowWindow(button, SW_HIDE);
                }
                self.incoming = Some(integration::suggestions(self.recent));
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
        if let Some(Ok(idx)) = self.incoming.as_ref().map(|rx| rx.try_recv()) {
            self.incoming = None;
            self.locations = idx.entries.into_iter().take(3).map(|e| e.path).collect();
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
        let count = self.locations.len() as i32;
        let height = if count > 0 { 76 } else { 38 };
        let y = if r.bottom + height <= mi.rcWork.bottom {
            r.bottom
        } else {
            (r.top - height).max(mi.rcWork.top)
        };
        let mut prev = RECT::default();
        GetWindowRect(self.bar, &mut prev);
        if IsWindowVisible(self.bar) == 0
            || (
                prev.left,
                prev.top,
                prev.right - prev.left,
                prev.bottom - prev.top,
            ) != (x, y, width, height)
        {
            MoveWindow(self.input, 154, 10, width - 166, 23, 1);
            for (i, p) in self.locations.iter().enumerate() {
                let space = (width - 16) / count;
                let name = p.file_name().unwrap_or(p.as_os_str()).to_string_lossy();
                let display = if self
                    .locations
                    .iter()
                    .filter(|other| other.file_name() == p.file_name())
                    .count()
                    > 1
                {
                    p.to_string_lossy().to_string()
                } else {
                    name.into_owned()
                };
                let max = ((space - 24) / 8).max(5) as usize;
                let short = if display.chars().count() > max {
                    format!(
                        "…{}",
                        display
                            .chars()
                            .rev()
                            .take(max - 1)
                            .collect::<Vec<_>>()
                            .into_iter()
                            .rev()
                            .collect::<String>()
                    )
                } else {
                    display
                };
                SetWindowTextW(self.buttons[i], wide(&short).as_ptr());
                MoveWindow(self.buttons[i], 8 + space * i as i32, 38, space - 6, 30, 1);
                ShowWindow(self.buttons[i], SW_SHOWNOACTIVATE);
            }
            SetWindowPos(
                self.bar,
                HWND_TOPMOST,
                x,
                y,
                width,
                height,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
        }
    }
}

// Out-of-context WinEvents are delivered on the installing thread.
// Only focus transitions are observed. No keyboard data is captured.
thread_local! {static WAKE:std::cell::Cell<HWND>=const{std::cell::Cell::new(null_mut())};}
use windows_sys::Win32::UI::Accessibility::{SetWinEventHook, UnhookWinEvent, HWINEVENTHOOK};
unsafe extern "system" fn wake(_: HWINEVENTHOOK, _: u32, _: HWND, _: i32, _: i32, _: u32, _: u32) {
    WAKE.with(|slot| {
        let h = slot.get();
        if !h.is_null() {
            PostMessageW(h, WM_APP + 60, 0, 0);
        }
    });
}
pub struct FocusEvents([HWINEVENTHOOK; 2]);
impl FocusEvents {
    pub unsafe fn new(main: HWND) -> Self {
        WAKE.with(|slot| slot.set(main));
        Self(
            [EVENT_SYSTEM_FOREGROUND, EVENT_OBJECT_FOCUS]
                .map(|event| SetWinEventHook(event, event, null_mut(), Some(wake), 0, 0, 0)),
        )
    }
    pub fn ready(&self) -> bool {
        self.0.iter().all(|h| !h.is_null())
    }
}
impl Drop for FocusEvents {
    fn drop(&mut self) {
        WAKE.with(|slot| slot.set(null_mut()));
        for h in self.0 {
            if !h.is_null() {
                unsafe {
                    UnhookWinEvent(h);
                }
            }
        }
    }
}
