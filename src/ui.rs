use super::*;
use std::cell::RefCell;
use windows_sys::Win32::UI::{Controls::*, Shell::*};
thread_local! {static ICONS:RefCell<std::collections::HashMap<String,usize>>=RefCell::new(Default::default());}
pub unsafe fn font(size: i32, weight: i32) -> HFONT {
    CreateFontW(
        -size,
        0,
        0,
        0,
        weight,
        0,
        0,
        0,
        1,
        0,
        0,
        5,
        0,
        wide("Segoe UI").as_ptr(),
    )
}
unsafe fn text(dc: HDC, s: &str, mut r: RECT, size: i32, weight: i32, color: u32, flags: u32) {
    let f = font(size, weight);
    let old = SelectObject(dc, f);
    SetTextColor(dc, color);
    SetBkMode(dc, TRANSPARENT as _);
    DrawTextW(
        dc,
        wide(s).as_ptr(),
        -1,
        &mut r,
        DT_NOPREFIX | DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | flags,
    );
    SelectObject(dc, old);
    DeleteObject(f);
}
unsafe fn icon(path: &str, dir: bool, app: bool) -> HICON {
    let key = if dir {
        "<folder>".to_string()
    } else if app {
        path.to_owned()
    } else {
        format!(".{}", path.rsplit('.').next().unwrap_or(""))
    };
    ICONS.with(|m| {
        if let Some(i) = m.borrow().get(&key).copied() {
            return i as _;
        }
        let mut info = SHFILEINFOW::default();
        let flags = SHGFI_ICON | if app { 0 } else { SHGFI_USEFILEATTRIBUTES };
        SHGetFileInfoW(
            wide(path).as_ptr(),
            if dir { 16 } else { 128 },
            &mut info,
            std::mem::size_of_val(&info) as _,
            flags,
        );
        let i = info.hIcon;
        let mut map = m.borrow_mut();
        if map.len() >= 256 {
            for (_, v) in map.drain() {
                DestroyIcon(v as _);
            }
        }
        if !i.is_null() {
            map.insert(key, i as usize);
        }
        i
    })
}
pub unsafe fn draw(l: isize) -> isize {
    let d = &*(l as *const DRAWITEMSTRUCT);
    let dc = d.hDC;
    let r = d.rcItem;
    let rect = |x, y, w, h| RECT {
        left: r.left + x,
        top: r.top + y,
        right: r.left + x + w,
        bottom: r.top + y + h,
    };
    let width = r.right - r.left;
    let fill = |c| {
        let br = CreateSolidBrush(c);
        FillRect(dc, &r, br);
        DeleteObject(br);
    };
    if d.CtlID == 14 {
        fill(0x261F1B);
        let f = CreateFontW(
            -20,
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
            wide("Segoe MDL2 Assets").as_ptr(),
        );
        let old = SelectObject(dc, f);
        SetTextColor(dc, 0xDFCDBA);
        SetBkMode(dc, TRANSPARENT as _);
        let mut rr = r;
        DrawTextW(
            dc,
            wide("").as_ptr(),
            -1,
            &mut rr,
            DT_SINGLELINE | DT_CENTER | DT_VCENTER,
        );
        SelectObject(dc, old);
        DeleteObject(f);
        return 1;
    }
    if (10..14).contains(&d.CtlID) {
        let active = GetWindowLongPtrW(d.hwndItem, GWLP_USERDATA) != 0;
        let label = ["All", "Apps", "Files", "Folders", "Settings"][(d.CtlID - 10) as usize];
        fill(if active {
            0x493729
        } else if d.itemState & 1 != 0 {
            0x473D34
        } else {
            0x261F1B
        });
        text(
            dc,
            label,
            r,
            15,
            600,
            if active { 0xFFCE83 } else { 0xDBCDC0 },
            DT_CENTER,
        );
        return 1;
    }
    if d.itemID == u32::MAX {
        return 1;
    }
    let len = SendMessageW(d.hwndItem, LB_GETTEXTLEN, d.itemID as _, 0);
    if !(1..65536).contains(&len) {
        return 1;
    }
    let mut b = vec![0u16; len as usize + 1];
    SendMessageW(d.hwndItem, LB_GETTEXT, d.itemID as _, b.as_mut_ptr() as _);
    let data = String::from_utf16_lossy(&b[..len as usize]);
    let Some((kind, path)) = data.split_at_checked(1) else {
        return 1;
    };
    let p = std::path::Path::new(path);
    let dir = kind == "D";
    let app = kind == "A";
    let shortcut = app && !path.to_lowercase().ends_with(".exe");
    let name = if app { p.file_stem() } else { p.file_name() }
        .unwrap_or(p.as_os_str())
        .to_string_lossy();
    let parent = p.parent().unwrap_or(p).to_string_lossy();
    let sel = d.itemState & ODS_SELECTED != 0;
    fill(if sel { 0x493729 } else { 0x261F1B });
    if sel {
        let br = CreateSolidBrush(0xFFCE83);
        FillRect(dc, &rect(0, 7, 3, 44), br);
        DeleteObject(br);
    }
    let i = icon(path, dir, app);
    if !i.is_null() {
        DrawIconEx(dc, 16, r.top + 13, i, 32, 32, 0, null_mut(), DI_NORMAL);
    }
    let (label, color) = if app {
        ("Application", 0xF5CC95)
    } else if dir {
        ("Folder", 0x88CDFB)
    } else {
        ("File", 0xBADCB0)
    };
    text(
        dc,
        &name,
        rect(64, if shortcut { 15 } else { 4 }, width - 190, 26),
        17,
        600,
        0xFFF7EF,
        0,
    );
    if !shortcut {
        text(
            dc,
            &parent,
            rect(64, 29, width - 190, 21),
            14,
            400,
            0xC6B5A7,
            DT_PATH_ELLIPSIS,
        );
    }
    text(
        dc,
        label,
        rect(width - 117, 12, 99, 32),
        14,
        500,
        color,
        DT_RIGHT,
    );
    1
}
