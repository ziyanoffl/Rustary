//! rust-explorer at WinRust 925a765. No shell dispatch or title-based detection.
use super::*;
use std::{
    ffi::OsString,
    os::windows::ffi::OsStringExt,
    path::{Path, PathBuf},
};
use windows_sys::Win32::System::DataExchange::COPYDATASTRUCT;

pub const ROOT: &str = "RustExplorer";

unsafe fn child(h: HWND, name: &str) -> HWND {
    if h.is_null() {
        return null_mut();
    }
    FindWindowExW(h, null_mut(), wide(name).as_ptr(), null())
}

unsafe fn address(h: HWND) -> HWND {
    child(child(h, "RxChrome"), "Edit")
}

pub unsafe fn explorer(h: HWND) -> bool {
    !address(h).is_null() && !child(h, "SysListView32").is_null()
}

pub unsafe fn pane(h: HWND, focus: HWND) -> bool {
    !focus.is_null()
        && GetParent(focus) == h
        && IsWindowVisible(focus) != 0
        && integration::class(focus) == "SysListView32"
        && !address(h).is_null()
}

// listing/load.rs writes address_text to both controls. The visible EDIT
// can contain a search query or an uncommitted path. Never read that input.
unsafe fn read_address(h: HWND) -> Option<PathBuf> {
    let edit = address(h);
    if edit.is_null() || IsWindowVisible(edit) != 0 {
        return None;
    }
    let mut text = vec![0u16; 32769];
    let mut n = 0;
    if SendMessageTimeoutW(
        edit,
        WM_GETTEXT,
        text.len(),
        text.as_mut_ptr() as _,
        SMTO_ABORTIFHUNG,
        150,
        &mut n,
    ) == 0
        || n == 0
        || n >= text.len() - 1
        || IsWindowVisible(edit) != 0
    {
        return None;
    }
    let mut caption = vec![0u16; n + 2];
    if GetWindowTextW(h, caption.as_mut_ptr(), caption.len() as _) as usize != n
        || text[..n] != caption[..n]
    {
        return None;
    }
    let path = PathBuf::from(OsString::from_wide(&text[..n]));
    path.is_absolute().then_some(path)
}

pub unsafe fn folder(h: HWND) -> Option<PathBuf> {
    read_address(h).filter(|p| p.is_dir())
}

pub unsafe fn folders() -> Vec<PathBuf> {
    let mut paths = Vec::new();
    let name = wide(ROOT);
    let mut h = null_mut();
    loop {
        h = FindWindowExW(null_mut(), h, name.as_ptr(), null());
        if h.is_null() {
            break;
        }
        if IsWindowVisible(h) != 0 && explorer(h) {
            if let Some(path) = read_address(h) {
                paths.push(path);
            }
        }
    }
    paths
}

fn payload(dir: &Path, file: Option<&std::ffi::OsStr>) -> Vec<u16> {
    dir.as_os_str()
        .encode_wide()
        .chain([0])
        .chain(file.unwrap_or_default().encode_wide())
        .chain([0])
        .collect()
}

pub unsafe fn navigate(h: HWND, dir: &Path, file: Option<&std::ffi::OsStr>) -> bool {
    // startup.rs give_selection_to_open_window: directory NUL basename NUL.
    let mut data = payload(dir, file);
    let packet = COPYDATASTRUCT {
        dwData: 0x5258_5441,
        cbData: (data.len() * 2) as u32,
        lpData: data.as_mut_ptr().cast(),
    };
    let mut result = 0;
    let ok = SendMessageTimeoutW(
        h,
        WM_COPYDATA,
        0,
        &packet as *const _ as _,
        SMTO_ABORTIFHUNG,
        750,
        &mut result,
    ) != 0
        && result == 1;
    if ok {
        SetForegroundWindow(h);
    }
    ok
}
#[test]
fn winrust_protocol() {
    let dir = Path::new(r"C:\日本");
    assert_eq!(payload(dir, None), wide("C:\\日本\0"));
    assert_eq!(
        payload(dir, Some("😀.txt".as_ref())),
        wide("C:\\日本\0😀.txt")
    );
}

// Real Win32 controls in a synthetic window. Never activate or automate a user window.
#[test]
fn pane_and_address() {
    unsafe {
        let instance = GetModuleHandleW(null());
        let root = wide(ROOT);
        let chrome = wide("RxChrome");
        for name in [&root, &chrome] {
            assert_ne!(
                RegisterClassW(&WNDCLASSW {
                    lpfnWndProc: Some(DefWindowProcW),
                    hInstance: instance,
                    lpszClassName: name.as_ptr(),
                    ..Default::default()
                }),
                0
            );
        }
        windows_sys::Win32::UI::Controls::InitCommonControls();
        let make = |parent: HWND, name: &str, style: u32| {
            let h = CreateWindowExW(
                WS_EX_NOACTIVATE,
                wide(name).as_ptr(),
                null(),
                style,
                0,
                0,
                1,
                1,
                parent,
                null_mut(),
                instance,
                null(),
            );
            assert!(!h.is_null());
            h
        };
        let h = make(null_mut(), ROOT, WS_POPUP);
        assert!(Target::detect(h).is_none());
        let bar = make(h, "RxChrome", WS_CHILD | WS_VISIBLE);
        let edit = make(bar, "EDIT", WS_CHILD);
        let list = make(h, "SysListView32", WS_CHILD | WS_VISIBLE);
        let rename = make(list, "EDIT", WS_CHILD | WS_VISIBLE);
        let target = Target::detect(h).unwrap();
        ShowWindow(h, SW_SHOWNOACTIVATE);
        assert!(pane(h, list));
        assert!(!pane(h, rename));
        assert!(!pane(h, bar));
        let dir = env!("CARGO_MANIFEST_DIR");
        SetWindowTextW(edit, wide(dir).as_ptr());
        assert!(folder(h).is_none());
        SetWindowTextW(h, wide(dir).as_ptr());
        assert_eq!(folder(h).as_deref(), Some(Path::new(dir)));
        ShowWindow(edit, SW_SHOWNOACTIVATE);
        assert!(!pane(h, edit));
        assert!(folder(h).is_none());
        DestroyWindow(h);
        assert!(!target.go(Path::new(dir)));
        for name in [&root, &chrome] {
            UnregisterClassW(name.as_ptr(), instance);
        }
    }
}
