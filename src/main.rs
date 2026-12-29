#![windows_subsystem = "windows"]
mod desktop;
mod edit;
mod integration;
mod popup;
mod ui;
mod winrust;
use integration::Target;
use notify::Watcher;
use rustary::{roots, scan, search_in};
use std::{
    os::windows::ffi::OsStrExt,
    ptr::{null, null_mut},
    sync::mpsc,
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::LibraryLoader::GetModuleHandleW,
    UI::{Input::KeyboardAndMouse::*, Shell::ShellExecuteW, WindowsAndMessaging::*},
};
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}

unsafe extern "system" fn proc_win(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX | WM_CTLCOLORSTATIC => desktop::dark(w as _),
        WM_ACTIVATE if w & 65535 == WA_INACTIVE as usize => {
            ShowWindow(h, SW_HIDE);
            0
        }
        WM_SETFOCUS => {
            SetFocus(GetDlgItem(h, 1));
            0
        }
        WM_MEASUREITEM if w == 2 && l != 0 => {
            (*(l as *mut windows_sys::Win32::UI::Controls::MEASUREITEMSTRUCT)).itemHeight = 58;
            1
        }
        WM_DRAWITEM if l != 0 && matches!(w, 2 | 10..=14) => ui::draw(l),
        WM_COMMAND if (10..=14).contains(&(w & 65535)) => {
            PostMessageW(h, WM_APP + 10, w & 65535, 0);
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        WM_COMMAND if (w >> 16) == LBN_DBLCLK as usize => {
            PostMessageW(h, WM_APP, 0, 0);
            0
        }
        WM_SIZE => {
            let width = l as i32 & 65535;
            let height = (l as i32 >> 16) & 65535;
            popup::layout(h, width, height);
            0
        }
        _ => DefWindowProcW(h, m, w, l),
    }
}
fn main() {
    unsafe { run() }
}
unsafe fn run() {
    windows_sys::Win32::System::Com::CoInitializeEx(null(), 2);
    let instance = GetModuleHandleW(null());
    let name = wide("Rustary");
    if !cfg!(test) {
        let prev = FindWindowW(name.as_ptr(), null());
        if !prev.is_null() {
            PostMessageW(prev, WM_APP + 42, 0, 0);
            SetForegroundWindow(prev);
            return;
        }
    }
    let class = WNDCLASSW {
        style: CS_DROPSHADOW,
        hIcon: LoadIconW(instance, 1usize as _),
        lpfnWndProc: Some(proc_win),
        hInstance: instance,
        lpszClassName: name.as_ptr(),
        hbrBackground: CreateSolidBrush(0x261F1B),
        hCursor: LoadCursorW(null_mut(), IDC_ARROW),
        ..Default::default()
    };
    if RegisterClassW(&class) == 0 {
        #[cfg(test)]
        panic!("Window initialization failed");
        #[cfg(not(test))]
        return;
    }
    let h = CreateWindowExW(
        0,
        name.as_ptr(),
        wide("Rustary  |  Local search").as_ptr(),
        WS_POPUP | WS_SYSMENU | WS_CLIPCHILDREN,
        CW_USEDEFAULT,
        CW_USEDEFAULT,
        648,
        64,
        null_mut(),
        null_mut(),
        instance,
        null(),
    );
    if h.is_null() {
        #[cfg(test)]
        panic!("Window initialization failed");
        #[cfg(not(test))]
        return;
    }
    let font = CreateFontW(
        -16,
        0,
        0,
        0,
        400,
        0,
        0,
        0,
        1,
        0,
        0,
        5,
        0,
        wide("Segoe UI").as_ptr(),
    );
    let child = |id: usize, kind: &str, style: u32| {
        let c = CreateWindowExW(
            0,
            wide(kind).as_ptr(),
            null(),
            WS_CHILD | WS_VISIBLE | style,
            0,
            0,
            0,
            0,
            h,
            id as _,
            instance,
            null(),
        );
        SendMessageW(c, WM_SETFONT, font as _, 1);
        c
    };
    let label = child(5, "STATIC", 3 | 0x200);
    let logo = LoadImageW(instance, 1usize as _, IMAGE_ICON, 28, 28, LR_DEFAULTCOLOR);
    SendMessageW(label, 0x170, logo as _, 0);
    let edit = child(1, "EDIT", ES_AUTOHSCROLL as u32);
    let list = child(
        2,
        "LISTBOX",
        WS_VSCROLL
            | (LBS_NOTIFY | LBS_OWNERDRAWFIXED | LBS_HASSTRINGS | LBS_NOINTEGRALHEIGHT) as u32,
    );
    let status = child(3, "STATIC", 0);
    SendMessageW(list, LB_SETITEMHEIGHT, 0, 58);
    SendMessageW(edit, WM_SETFONT, ui::font(23, 500) as _, 1);
    windows_sys::Win32::UI::Shell::SetWindowSubclass(edit, Some(popup::hint), 1, 0);
    let corner = 2u32;
    windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute(h, 33, &corner as *const _ as _, 4);
    let mut pos = popup::Position::at(GetForegroundWindow(), false);
    for i in 10..=14 {
        let control = child(i, "BUTTON", BS_OWNERDRAW as u32);
        SetWindowLongPtrW(control, GWLP_USERDATA, (i == 10) as isize);
    }
    let mut filter = 0usize;
    let mut settings: Option<std::process::Child> = None;
    let mut excludes = rustary::settings::excludes();
    let enabled = 1i32;
    windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute(h, 20, &enabled as *const _ as _, 4);
    for control in [edit, list] {
        windows_sys::Win32::UI::Controls::SetWindowTheme(
            control,
            wide("DarkMode_Explorer").as_ptr(),
            null(),
        );
    }
    let mut desk = desktop::Desk::new(h, instance);
    let focus = if cfg!(test) {
        None
    } else {
        Some(desktop::FocusEvents::new(h))
    };
    let changes = rustary::updates::Changes::default();
    let watch = || {
        let queue = changes.clone();
        let rules = rustary::settings::excludes();
        if cfg!(test) {
            None
        } else {
            notify::recommended_watcher(move |event: notify::Result<notify::Event>| {
                queue.record(event, &rules)
            })
            .ok()
            .map(|mut w| {
                for root in roots() {
                    let _ = w.watch(&root, notify::RecursiveMode::Recursive);
                }
                w
            })
        }
    };
    let mut watcher = watch();
    let mut patch: Option<mpsc::Receiver<rustary::updates::Delta>> = None;
    let mut scanning = true;
    let start = || {
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(if cfg!(test) {
                scan(vec![
                    std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src")
                ])
            } else {
                rustary::desktop_scan(roots())
            });
        });
        rx
    };
    let mut primary =
        !cfg!(test) && RegisterHotKey(h, 1, MOD_ALT | MOD_NOREPEAT, VK_SPACE as u32) != 0;
    let mut fallback = !cfg!(test)
        && !primary
        && RegisterHotKey(h, 2, MOD_ALT | MOD_SHIFT | MOD_NOREPEAT, VK_SPACE as u32) != 0;
    let mut registered = primary || fallback;
    let title = |target: Option<Target>, primary: bool, fallback: bool| {
        let mode = match target {
            Some(t) if t.dialog => "Change Open/Save folder",
            Some(_) => "Navigate Explorer",
            None => "Local search",
        };
        let key = if primary {
            "Alt+Space"
        } else if fallback {
            "Alt+Shift+Space (Alt+Space busy)"
        } else {
            "Shortcuts unavailable"
        };
        SetWindowTextW(h, wide(&format!("Rustary  |  {mode}  |  {key}")).as_ptr());
    };
    let mut retry = std::time::Instant::now();
    let mut return_to: HWND = null_mut();
    let mut target: Option<Target> = None;
    let mut context: Option<std::path::PathBuf> = None;
    let mut base_count = 0;
    let mut local_rx = None;
    let mut folders = None;
    let mut folder_rx = None;
    let mut quick = false;
    let mut rx = start();
    let mut last_interval = 25;
    let mut stress_step = 0usize;
    let mut index: Option<rustary::Index> = None;
    let mut last = None;
    let mut hits: Vec<usize> = vec![];
    let mut rect = RECT::default();
    GetClientRect(h, &mut rect);
    SendMessageW(h, WM_SIZE, 0, ((rect.bottom << 16) | rect.right) as _);
    pos.apply(h, false, 0);
    if cfg!(test) {
        SetWindowTextW(edit, wide("file: main.rs").as_ptr());
    } else {
        ShowWindow(h, SW_SHOW);
    }
    if !cfg!(test) {
        SetFocus(edit);
    }
    title(target, primary, fallback);
    SetTimer(h, 1, if cfg!(test) { 10 } else { 25 }, None);
    let deadline = std::time::Instant::now();
    let mut msg = MSG::default();
    while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
        if cfg!(test) && msg.message != WM_TIMER {
            continue;
        }
        if (msg.hwnd == edit || msg.hwnd == desk.input) && edit::consume(&msg) {
            continue;
        }
        let key = if msg.message == WM_KEYDOWN {
            msg.wParam as u16
        } else {
            0
        };
        if msg.hwnd == h && msg.message == WM_APP + 42 {
            SetWindowTextW(edit, wide("").as_ptr());
            filter = 0;
            target = None;
            quick = false;
            last = None;
            context = None;
            local_rx = None;
            if let Some(idx) = index.as_mut() {
                idx.entries.truncate(base_count);
            }
            pos = popup::Position::at(GetForegroundWindow(), false);
            pos.apply(h, false, 0);
            ShowWindow(h, SW_SHOW);
            SetForegroundWindow(h);
            SetFocus(edit);
            continue;
        }
        if (msg.message == WM_APP + 10 && msg.wParam == 14) || key == VK_F2 {
            if settings.is_none() {
                let file = rustary::settings::file();
                let _ = std::fs::create_dir_all(file.parent().unwrap());
                settings = integration::shell(include_str!("settings.ps1"))
                    .env("RUSTARY_SETTINGS", file)
                    .env("RUSTARY_RULES", rustary::settings::config())
                    .env("RUSTARY_DEFAULTS", rustary::settings::defaults())
                    .spawn()
                    .ok();
            }
            continue;
        }
        if (msg.message == WM_APP + 10 && (10..=13).contains(&msg.wParam))
            || (key == VK_TAB && msg.hwnd != desk.input)
        {
            filter = if key == VK_TAB {
                (filter + 1) % 4
            } else {
                msg.wParam - 10
            };
            quick = false;
            last = None;
            SetFocus(edit);
            continue;
        }
        if msg.hwnd == desk.input && key == VK_ESCAPE {
            SetForegroundWindow(desk.dialog);
            continue;
        }
        let bar = msg.message == desktop::BAR_OPEN;
        let typing = msg.message == WM_HOTKEY && msg.wParam >= desktop::FIRST;
        if bar || typing || (msg.message == WM_HOTKEY && matches!(msg.wParam, 1 | 2)) {
            let front = if bar {
                desk.dialog
            } else {
                GetForegroundWindow()
            };
            let seed = if bar {
                if !Target::detect(front).is_some_and(|v| v.dialog) {
                    continue;
                }
                let mut b = [0u16; 1024];
                let n = GetWindowTextW(desk.input, b.as_mut_ptr(), 1024);
                SetWindowTextW(desk.input, wide("").as_ptr());
                String::from_utf16_lossy(&b[..n as usize])
            } else if typing {
                let Some(c) = desk.letter(front, msg.wParam) else {
                    continue;
                };
                c
            } else {
                String::new()
            };
            desk.keys(false);
            ShowWindow(desk.bar, SW_HIDE);
            if front == h && IsWindowVisible(h) != 0 && IsIconic(h) == 0 {
                ShowWindow(h, SW_HIDE);
                continue;
            }
            filter = 0;
            return_to = front;
            target = Target::detect(front);
            pos = popup::Position::at(front, typing);
            pos.apply(h, false, 0);
            hits.clear();
            SendMessageW(list, LB_RESETCONTENT, 0, 0);
            context = None;
            if let Some(idx) = index.as_mut() {
                idx.entries.truncate(base_count);
            }
            local_rx = target
                .filter(|t| !t.dialog)
                .map(|_| integration::local_entries(front));
            quick = !bar && target.is_some_and(|t| t.dialog);
            folders = None;
            folder_rx = quick.then(integration::open_folders);
            last = None;
            SetWindowTextW(edit, wide(&seed).as_ptr());
            SendMessageW(
                edit,
                0xB1,
                seed.encode_utf16().count(),
                seed.encode_utf16().count() as _,
            );
            title(target, primary, fallback);
            ShowWindow(h, SW_SHOW);
            SetForegroundWindow(h);
            SetFocus(edit);
            continue;
        }
        if key == VK_F6 {
            filter = 0;
            quick = !quick;
            if quick {
                folders = None;
                folder_rx = Some(integration::open_folders());
            }
            last = None;
            SetFocus(edit);
            continue;
        }
        if key == VK_ESCAPE {
            if IsWindow(return_to) != 0 && return_to != h {
                SetForegroundWindow(return_to);
            }
            if registered {
                ShowWindow(h, SW_HIDE);
            } else {
                ShowWindow(h, SW_MINIMIZE);
            }
            continue;
        }
        if key == VK_F5 && !scanning {
            patch = None;
            scanning = true;
            quick = false;
            rx = start();
            last = None;
            continue;
        }
        if matches!(key, VK_UP | VK_DOWN | VK_NEXT | VK_PRIOR) {
            SendMessageW(list, WM_KEYDOWN, msg.wParam, msg.lParam);
            continue;
        }
        if msg.message == desktop::SUGGEST {
            desk.open_suggestion(msg.wParam, msg.lParam as HWND);
            continue;
        }
        if msg.hwnd == list && msg.message == WM_LBUTTONUP {
            let point = SendMessageW(list, LB_ITEMFROMPOINT, 0, msg.lParam);
            let sel = SendMessageW(list, LB_GETCURSEL, 0, 0);
            DispatchMessageW(&msg);
            if point >= 0 && point == sel {
                PostMessageW(h, WM_APP, 0, 0);
            }
            continue;
        }
        if key == VK_RETURN || msg.message == WM_APP {
            if let Some(idx) = if quick {
                folders.as_ref()
            } else {
                index.as_ref()
            } {
                let mut input = [0u16; 1024];
                let n = GetWindowTextW(edit, input.as_mut_ptr(), 1024);
                let current = String::from_utf16_lossy(&input[..n as usize]);

                if current.is_empty() && !quick && filter == 0 {
                    continue;
                }
                let selection = if last.as_ref() != Some(&current) {
                    if key != VK_RETURN {
                        continue;
                    }
                    search_in(idx, &query(&current, filter), 1, context.as_deref())
                        .first()
                        .copied()
                } else {
                    hits.get(SendMessageW(list, LB_GETCURSEL, 0, 0) as usize)
                        .copied()
                };
                if let Some(i) = selection {
                    let Some(entry) = idx.entries.get(i) else {
                        continue;
                    };
                    let selected = &entry.path;
                    if let Some(t) = target {
                        let directory = selected.is_dir();
                        if t.dialog || directory || GetKeyState(VK_CONTROL as i32) < 0 {
                            let folder = if directory {
                                selected.as_path()
                            } else {
                                selected.parent().unwrap_or(selected)
                            };
                            if t.navigate(
                                folder,
                                if directory {
                                    None
                                } else {
                                    selected.file_name()
                                },
                            ) {
                                ShowWindow(h, SW_HIDE);
                            } else {
                                ShowWindow(h, SW_SHOW);
                                SetForegroundWindow(h);
                                SetWindowTextW(status,wide("Navigation unavailable. Try a standard dialog or a single Explorer tab.").as_ptr());
                            }
                            continue;
                        }
                    }
                    if *selected == rustary::system_notepad() {
                        match std::process::Command::new(selected).spawn() {
                            Ok(_) => {
                                ShowWindow(h, SW_HIDE);
                            }
                            Err(e) => {
                                SetWindowTextW(
                                    status,
                                    wide(&format!("Notepad could not start: {e}")).as_ptr(),
                                );
                            }
                        }
                        continue;
                    }
                    let path: Vec<u16> = idx.entries[i]
                        .path
                        .as_os_str()
                        .encode_wide()
                        .chain([0])
                        .collect();
                    if ShellExecuteW(h, null(), path.as_ptr(), null(), null(), SW_SHOWNORMAL)
                        as usize
                        <= 32
                    {
                        SetWindowTextW(status, wide("Could not open selection").as_ptr());
                    } else if registered {
                        ShowWindow(h, SW_HIDE);
                    }
                }
            }
            continue;
        }
        if (msg.message == WM_TIMER || msg.message == WM_APP + 60) && msg.hwnd == h {
            if !cfg!(test) {
                desk.tick();
                let front = GetForegroundWindow();
                let interval = if front == h || front == desk.bar || !desk.dialog.is_null() {
                    25
                } else if !focus.as_ref().is_some_and(|f| f.ready()) {
                    50
                } else if integration::class(front) == "#32770" {
                    100
                } else {
                    350
                };
                if last_interval != interval {
                    SetTimer(h, 1, interval, None);
                    last_interval = interval;
                }
            }
            if let Some(Ok(Some(done))) = settings.as_mut().map(|s| s.try_wait()) {
                settings = None;
                if done.success() {
                    excludes = rustary::settings::excludes();
                    patch = None;
                    watcher.take();
                    watcher = watch();
                    rx = start();
                    scanning = true;
                    index = None;
                    last = None;
                    context = None;
                    local_rx = None;
                    quick = false;
                    filter = 0;
                }
                ShowWindow(h, SW_SHOW);
                SetForegroundWindow(h);
                SetFocus(edit);
            }
            if !scanning && patch.is_none() {
                match changes.take() {
                    Some(rustary::updates::Batch::Recover) => {
                        rx = start();
                        scanning = true;
                    }
                    Some(rustary::updates::Batch::Paths(paths)) => {
                        let (tx, pr) = mpsc::channel();
                        patch = Some(pr);
                        std::thread::spawn(move || {
                            let _ = tx.send(rustary::updates::Delta::collect(paths));
                        });
                    }
                    None => {}
                }
            }
            if !cfg!(test) && !primary && retry.elapsed().as_secs() >= 5 {
                retry = std::time::Instant::now();
                if RegisterHotKey(h, 1, MOD_ALT | MOD_NOREPEAT, VK_SPACE as u32) != 0 {
                    if fallback {
                        UnregisterHotKey(h, 2);
                        fallback = false;
                    }
                    primary = true;
                    registered = true;
                    title(target, primary, fallback);
                }
            }
            if cfg!(test) {
                assert!(deadline.elapsed().as_secs() < 10);
            }
            if let Some(Ok(f)) = folder_rx.as_ref().map(|rx| rx.try_recv()) {
                folders = Some(f);
                folder_rx = None;
                last = None;
            }
            // Defer background swaps while a visible selection is in use.
            let hold = !scanning
                && base_count > 0
                && index.is_some()
                && IsWindowVisible(h) != 0
                && GetWindowTextLengthW(edit) > 0;
            if !hold && !scanning {
                if let Some(result) = patch.as_ref().map(|p| p.try_recv()) {
                    match result {
                        Ok(delta) => {
                            patch = None;
                            if let Some(idx) = index.as_mut() {
                                idx.entries.truncate(base_count);
                                delta.apply(idx);
                                base_count = idx.entries.len();
                                last = None;
                                if let Some(path) = context.clone() {
                                    if IsWindowVisible(h) != 0 {
                                        local_rx = Some(integration::list_folder(path));
                                    }
                                }
                            }
                        }
                        Err(mpsc::TryRecvError::Disconnected) => {
                            patch = None;
                            rx = start();
                            scanning = true;
                        }
                        _ => {}
                    }
                }
            }
            // A late folder response or rescan can reorder results after the user
            // has moved off the first hit. Remember the path only on a refresh.
            let replacement = (!hold).then(|| rx.try_recv().ok()).flatten();
            let local = match local_rx.as_ref().map(|r| r.try_recv()) {
                Some(Ok(items)) => {
                    local_rx = None;
                    Some(items)
                }
                Some(Err(mpsc::TryRecvError::Disconnected)) => {
                    local_rx = None;
                    None
                }
                _ => None,
            };
            let preserve = if !quick && (replacement.is_some() || local.is_some()) {
                let previous = last.take();
                let row = SendMessageW(list, LB_GETCURSEL, 0, 0);
                if row > 0 {
                    hits.get(row as usize)
                        .and_then(|&i| index.as_ref()?.entries.get(i))
                        .map(|e| (previous, e.path.clone()))
                } else {
                    None
                }
            } else {
                None
            };
            if let Some(idx) = replacement {
                scanning = false;
                base_count = idx.entries.len();
                index = Some(idx);
                if local.is_none() {
                    if let Some(p) = context.clone() {
                        local_rx = Some(integration::list_folder(p));
                    }
                }
            }
            if local_rx.is_some() && index.is_none() {
                index = Some(rustary::Index::default());
                base_count = 0;
            }
            if let Some((path, mut extra)) = local {
                let idx = index.get_or_insert_with(rustary::Index::default);
                if idx.entries.is_empty() {
                    base_count = 0;
                }
                idx.entries.truncate(base_count);
                let known: std::collections::HashSet<_> = idx
                    .entries
                    .iter()
                    .filter(|e| e.path.parent() == Some(path.as_path()))
                    .map(|e| e.path.as_path())
                    .collect();
                extra.retain(|e| {
                    !known.contains(e.path.as_path())
                        && !rustary::settings::excluded(&e.path, &excludes)
                });
                idx.entries.extend(extra);
                context = Some(path);
            }

            if !cfg!(test) && IsWindowVisible(h) == 0 {
                continue;
            }
            if let Some(idx) = if quick {
                folders.as_ref()
            } else {
                index.as_ref()
            } {
                let mut buf = [0u16; 1024];
                let len = GetWindowTextW(edit, buf.as_mut_ptr(), 1024);
                let q = String::from_utf16_lossy(&buf[..len as usize]);
                if last.as_ref() != Some(&q) {
                    for i in 0..4 {
                        let btn = GetDlgItem(h, 10 + i);
                        SetWindowLongPtrW(btn, GWLP_USERDATA, (i as usize == filter) as isize);
                        InvalidateRect(btn, null(), 1);
                    }
                    let expand = !q.is_empty() || quick || filter != 0;
                    hits = if expand {
                        search_in(idx, &query(&q, filter), 100, context.as_deref())
                    } else {
                        Vec::new()
                    };
                    pos.apply(h, expand, hits.len());
                    let row = preserve
                        .filter(|(previous, _)| previous.as_ref() == Some(&q))
                        .and_then(|(_, p)| hits.iter().position(|&i| idx.entries[i].path == p))
                        .unwrap_or(0);
                    last = Some(q);
                    SendMessageW(list, WM_SETREDRAW, 0, 0);
                    SendMessageW(list, LB_RESETCONTENT, 0, 0);
                    for &i in &hits {
                        let path: Vec<u16> = std::iter::once(idx.entries[i].kind() as u16)
                            .chain(idx.entries[i].path.as_os_str().encode_wide())
                            .chain([0])
                            .collect();
                        SendMessageW(list, LB_ADDSTRING, 0, path.as_ptr() as _);
                    }
                    SendMessageW(list, LB_SETCURSEL, row, 0);
                    SendMessageW(list, WM_SETREDRAW, 1, 0);
                    InvalidateRect(list, null(), 1);
                    if cfg!(test) {
                        assert_eq!(SendMessageW(list, LB_GETCOUNT, 0, 0) as usize, hits.len());
                        if stress_step < 120 {
                            if stress_step.is_multiple_of(4) {
                                assert_eq!(
                                    hits.len(),
                                    1,
                                    "step {stress_step} query {last:?} entries {}",
                                    idx.entries.len()
                                );
                            }
                            stress_step += 1;
                            pos = popup::Position::at(h, stress_step % 2 == 1);
                            let next =
                                ["file: main.rs", "a", "zzz_missing_123", ""][stress_step % 4];
                            SetWindowTextW(edit, wide(next).as_ptr());
                            continue;
                        }
                        assert_eq!(SendMessageW(list, LB_GETCOUNT, 0, 0), 1);
                        assert_eq!(SendMessageW(list, LB_GETCURSEL, 0, 0), 0);
                        assert!(idx.entries[hits[0]].path.ends_with("main.rs"));
                        DestroyWindow(h);
                        continue;
                    }
                    if hits.is_empty() {
                        SetWindowTextW(
                            status,
                            wide("No matches    ·    Try a shorter name or a different category")
                                .as_ptr(),
                        );
                        continue;
                    }
                    let label = if quick {
                        "Explorer folders  |  F6 all files"
                    } else {
                        "F6  Open folders"
                    };
                    SetWindowTextW(
                        status,
                        wide(&format!(
                            "{}        {} results        Enter  Open        F5  Rescan        Esc  Hide",
                            label,
                            hits.len()
                        ))
                        .as_ptr(),
                    );
                }
            } else {
                pos.apply(h, quick || GetWindowTextLengthW(edit) > 0, 0);
                SendMessageW(list, LB_RESETCONTENT, 0, 0);
                SetWindowTextW(
                    status,
                    wide(if quick {
                        "Reading Explorer folders...   F6 all files"
                    } else {
                        "Indexing..."
                    })
                    .as_ptr(),
                );
            }
            continue;
        }
        TranslateMessage(&msg);
        DispatchMessageW(&msg);
    }
    desk.keys(false);
    DestroyWindow(desk.bar);
    DeleteObject(font);
    if primary {
        UnregisterHotKey(h, 1);
    }
    if fallback {
        UnregisterHotKey(h, 2);
    }
}

#[test]
fn gui_search() {
    unsafe { run() }
}

fn query(q: &str, i: usize) -> String {
    format!("{}{}", ["", "app: ", "regular: ", "folder: "][i], q)
}
