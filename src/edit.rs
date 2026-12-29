use super::*;
use windows_sys::Win32::UI::Controls::{EM_GETSEL, EM_REPLACESEL, EM_SETSEL};

unsafe fn selection(h: HWND) -> (u32, u32) {
    let (mut a, mut b) = (0u32, 0u32);
    SendMessageW(
        h,
        EM_GETSEL,
        &mut a as *mut _ as usize,
        &mut b as *mut _ as isize,
    );
    (a, b)
}

// Called only for Rustary's two EDITs, before TranslateMessage.
pub unsafe fn consume(m: &MSG) -> bool {
    if m.message == WM_CHAR && m.wParam == 0x7f {
        return true;
    }
    if m.message != WM_KEYDOWN
        || m.wParam != VK_BACK as usize
        || GetKeyState(VK_CONTROL as i32) >= 0
        || GetKeyState(VK_MENU as i32) < 0
    {
        return false;
    }
    let h = m.hwnd;
    let (a, b) = selection(h);
    if a == b {
        if a == 0 {
            return true;
        }
        // Let EDIT resolve Ctrl+Left using its own word and Unicode rules.
        SendMessageW(h, WM_KEYDOWN, VK_LEFT as usize, 1);
        let start = selection(h).0;
        SendMessageW(h, EM_SETSEL, start as usize, b as isize);
    }
    SendMessageW(h, EM_REPLACESEL, 1, [0u16].as_ptr() as _);
    true
}

#[test]
fn native_edit() {
    unsafe {
        let h = CreateWindowExW(
            0,
            wide("EDIT").as_ptr(),
            null(),
            WS_POPUP | ES_AUTOHSCROLL as u32,
            0,
            0,
            300,
            30,
            null_mut(),
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        assert!(!h.is_null());
        let mut old = [0u8; 256];
        assert_ne!(GetKeyboardState(old.as_mut_ptr()), 0);
        let mut keys = [0u8; 256];
        keys[VK_CONTROL as usize] = 128;
        keys[VK_BACK as usize] = 128;
        assert_ne!(SetKeyboardState(keys.as_ptr()), 0);
        let mut key = MSG {
            hwnd: h,
            message: WM_KEYDOWN,
            wParam: VK_BACK as usize,
            lParam: 0xe0001,
            ..Default::default()
        };
        TranslateMessage(&key);
        DispatchMessageW(&key);
        let mut ch = MSG::default();
        assert_ne!(PeekMessageW(&mut ch, h, WM_CHAR, WM_CHAR, PM_REMOVE), 0);
        DispatchMessageW(&ch);
        let read = || {
            let mut buf = [0u16; 100];
            let n = GetWindowTextW(h, buf.as_mut_ptr(), 100);
            String::from_utf16(&buf[..n as usize]).unwrap()
        };
        eprintln!(
            "unhandled Ctrl+Backspace WM_CHAR={:#x}, EDIT={:?}",
            ch.wParam,
            read()
        );
        assert_eq!(ch.wParam, 127);
        assert_eq!(read(), "\u{7f}");
        assert!(consume(&ch));
        for (s, a, b, want) in [
            ("hello world", 11, 11, "hello "),
            ("hello world again", 11, 11, "hello  again"),
            ("hello", 5, 5, ""),
            ("", 0, 0, ""),
            ("a😀b", 1, 3, "ab"),
            ("😀 café", 7, 7, "😀 "),
        ] {
            SetWindowTextW(h, wide(s).as_ptr());
            SendMessageW(h, EM_SETSEL, a, b);
            assert!(consume(&key));
            assert_eq!(read(), want);
        }
        assert!(consume(&key));
        assert_eq!(read(), "");
        for k in [
            VK_DELETE, VK_A, VK_C, VK_V, VK_X, VK_LEFT, VK_RIGHT, VK_HOME, VK_END,
        ] {
            key.wParam = k as usize;
            assert!(!consume(&key));
        }
        key.wParam = VK_BACK as usize;
        keys[VK_MENU as usize] = 128;
        SetKeyboardState(keys.as_ptr());
        assert!(!consume(&key));
        SetKeyboardState([0u8; 256].as_ptr());
        assert!(!consume(&key));
        SetWindowTextW(h, wide("abc").as_ptr());
        SendMessageW(h, EM_SETSEL, 2, 2);
        SendMessageW(h, WM_CHAR, 8, 1);
        assert_eq!(read(), "ac");
        SendMessageW(h, WM_KEYDOWN, VK_DELETE as usize, 1);
        assert_eq!(read(), "a");
        SetKeyboardState(old.as_ptr());
        DestroyWindow(h);
    }
}
