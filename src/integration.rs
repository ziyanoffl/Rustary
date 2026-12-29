use super::*;
use std::{
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::Command,
    thread,
    time::Duration,
};

pub fn shell(script: &str) -> Command {
    let mut cmd = Command::new(
        std::path::PathBuf::from(std::env::var_os("SystemRoot").unwrap())
            .join(r"System32\WindowsPowerShell\v1.0\powershell.exe"),
    );
    cmd.creation_flags(0x08000000)
        .args(["-NoProfile", "-NonInteractive", "-Command", script]);
    cmd
}
pub fn open_folders() -> mpsc::Receiver<rustary::Index> {
    suggestions(0)
}
pub fn suggestions(preferred: usize) -> mpsc::Receiver<rustary::Index> {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let mut idx = rustary::Index::default();
        let mut add = |path: PathBuf| {
            if path.is_absolute()
                && path.is_dir()
                && !idx
                    .entries
                    .iter()
                    .any(|e| e.path.as_os_str().eq_ignore_ascii_case(path.as_os_str()))
            {
                idx.entries.push(rustary::Entry::new(path, true));
            }
        };
        let active = if preferred != 0 {
            Some(current_folder(preferred as HWND))
        } else {
            None
        };
        if let Ok(out) = shell(
            r#"[Console]::OutputEncoding=[Text.UTF8Encoding]::new($false)
 foreach($w in (New-Object -ComObject Shell.Application).Windows()){
 if($w.FullName -like '*\explorer.exe'){$w.Document.Folder.Self.Path}}"#,
        )
        .output()
        {
            for line in String::from_utf8_lossy(&out.stdout).lines() {
                add(line.into());
            }
        }
        for path in unsafe { winrust::folders() } {
            add(path);
        }
        if let Some(Ok(p)) = active.map(|r| r.recv_timeout(Duration::from_millis(800))) {
            idx.entries
                .retain(|e| !e.path.as_os_str().eq_ignore_ascii_case(p.as_os_str()));
            idx.entries.insert(0, rustary::Entry::new(p, true));
        }
        let _ = tx.send(idx);
    });
    rx
}
pub unsafe fn class(h: HWND) -> String {
    let mut buf = [0u16; 128];
    let n = GetClassNameW(h, buf.as_mut_ptr(), 128);
    String::from_utf16_lossy(&buf[..n as usize])
}
unsafe extern "system" fn shell_view(h: HWND, found: LPARAM) -> i32 {
    if class(h) == "SHELLDLL_DefView" {
        *(found as *mut bool) = true;
        return 0;
    }
    1
}
#[derive(Clone, Copy)]
pub struct Target {
    h: HWND,
    pid: u32,
    pub dialog: bool,
    winrust: bool,
}
impl Target {
    pub unsafe fn detect(h: HWND) -> Option<Self> {
        let name = class(h);
        let dialog = match name.as_str() {
            winrust::ROOT if winrust::explorer(h) => false,
            "CabinetWClass" => false,
            "#32770" => {
                let mut found = false;
                EnumChildWindows(h, Some(shell_view), &mut found as *mut bool as _);
                if !found {
                    return None;
                }
                true
            }
            _ => return None,
        };
        let mut pid = 0;
        GetWindowThreadProcessId(h, &mut pid);
        Some(Self {
            h,
            pid,
            dialog,
            winrust: name == winrust::ROOT,
        })
    }
    pub unsafe fn go(self, path: &Path) -> bool {
        self.navigate(path, None)
    }
    pub unsafe fn navigate(self, path: &Path, file: Option<&std::ffi::OsStr>) -> bool {
        let Some(now) = Self::detect(self.h) else {
            return false;
        };
        if now.pid != self.pid
            || now.winrust != self.winrust
            || now.dialog != self.dialog
            || !path.is_dir()
        {
            return false;
        }
        if self.winrust {
            return winrust::navigate(self.h, path, file);
        }
        if !self.dialog {
            let ok = shell(include_str!("tab.ps1"))
                .env("RUSTARY_ACTION", "go")
                .env("RUSTARY_HWND", (self.h as usize).to_string())
                .env("RUSTARY_PATH", path)
                .status()
                .is_ok_and(|s| s.success());
            if ok {
                SetForegroundWindow(self.h);
            }
            return ok;
        }
        SetForegroundWindow(self.h);
        for _ in 0..30 {
            if GetForegroundWindow() == self.h
                && [VK_MENU, VK_CONTROL, VK_SHIFT, VK_RETURN]
                    .iter()
                    .all(|k| GetAsyncKeyState(*k as i32) >= 0)
            {
                break;
            }
            thread::sleep(Duration::from_millis(10));
        }
        if GetForegroundWindow() != self.h
            || [VK_MENU, VK_CONTROL, VK_SHIFT, VK_RETURN]
                .iter()
                .any(|k| GetAsyncKeyState(*k as i32) < 0)
        {
            return false;
        }
        let keys = [
            (VK_CONTROL, 0),
            (VK_L, 0),
            (VK_L, KEYEVENTF_KEYUP),
            (VK_CONTROL, KEYEVENTF_KEYUP),
        ]
        .map(|(vk, flags)| INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 {
                ki: KEYBDINPUT {
                    wVk: vk,
                    dwFlags: flags,
                    ..Default::default()
                },
            },
        });
        if SendInput(4, keys.as_ptr(), std::mem::size_of::<INPUT>() as i32) != 4 {
            return false;
        }
        for _ in 0..40 {
            thread::sleep(Duration::from_millis(15));
            if GetForegroundWindow() != self.h {
                return false;
            }
            let mut info = GUITHREADINFO {
                cbSize: std::mem::size_of::<GUITHREADINFO>() as _,
                ..Default::default()
            };
            if GetGUIThreadInfo(0, &mut info) == 0 {
                continue;
            }
            let edit = info.hwndFocus;
            if class(edit) != "Edit" || GetAncestor(edit, GA_ROOT) != self.h {
                continue;
            }
            let mut p = GetParent(edit);
            while !p.is_null() && p != self.h {
                if matches!(
                    class(p).as_str(),
                    "Address Band Root" | "Breadcrumb Parent" | "msctls_progress32"
                ) {
                    let text: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
                    let mut result = 0;
                    if SendMessageTimeoutW(
                        edit,
                        WM_SETTEXT,
                        0,
                        text.as_ptr() as _,
                        SMTO_ABORTIFHUNG,
                        500,
                        &mut result,
                    ) == 0
                        || result == 0
                    {
                        return false;
                    }
                    if GetForegroundWindow() != self.h
                        || GetGUIThreadInfo(0, &mut info) == 0
                        || info.hwndFocus != edit
                    {
                        return false;
                    }
                    return PostMessageW(edit, WM_KEYDOWN, VK_RETURN as _, 1) != 0;
                }
                p = GetParent(p);
            }
        }
        false
    }
}

#[test]
#[ignore = "Interactive Windows desktop required"]
fn desktop_checks() {
    unsafe {
        let hot = RegisterHotKey(null_mut(), 4, MOD_ALT | MOD_NOREPEAT, VK_SPACE as u32);
        eprintln!("Alt+Space registered {hot}, code {}", GetLastError());
        if hot == 0 {
            assert_ne!(
                RegisterHotKey(
                    null_mut(),
                    4,
                    MOD_ALT | MOD_SHIFT | MOD_NOREPEAT,
                    VK_SPACE as u32
                ),
                0
            );
        }
        UnregisterHotKey(null_mut(), 4);
        eprintln!(
            "Shortcut test, {} Explorer folders",
            open_folders()
                .recv_timeout(Duration::from_secs(8))
                .unwrap()
                .entries
                .len()
        );
        for kind in ["Open", "Save"] {
            let title = format!("Rustary {} test {}", kind, std::process::id());
            let mut child = shell(
                r#"Add-Type -AssemblyName System.Windows.Forms
 $d=New-Object ('System.Windows.Forms.'+$env:KIND+'FileDialog')
 $d.Title=$env:TITLE
 $d.InitialDirectory=$env:BASE
 $d.FileName='untouched.txt'
 $null=$d.ShowDialog()"#,
            )
            .env("KIND", kind)
            .env("TITLE", &title)
            .env("BASE", env!("CARGO_MANIFEST_DIR"))
            .spawn()
            .unwrap();
            let mut ok = false;
            for _ in 0..65 {
                thread::sleep(Duration::from_millis(100));
                let h = FindWindowW(wide("#32770").as_ptr(), wide(&title).as_ptr());
                if h.is_null() {
                    continue;
                }
                thread::sleep(Duration::from_millis(650));
                let dest = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src");
                let sent = Target::detect(h).is_some_and(|t| t.go(&dest));
                thread::sleep(Duration::from_millis(700));
                eprintln!("{kind} sent {sent}");
                let mut values = Vec::<String>::new();
                unsafe extern "system" fn collect(h: HWND, l: LPARAM) -> i32 {
                    let mut b = [0u16; 1024];
                    let mut n = 0;
                    SendMessageTimeoutW(
                        h,
                        WM_GETTEXT,
                        1024,
                        b.as_mut_ptr() as _,
                        SMTO_ABORTIFHUNG,
                        100,
                        &mut n,
                    );
                    if n > 0 && n < 1024 {
                        (*(l as *mut Vec<String>)).push(String::from_utf16_lossy(&b[..n]));
                    }
                    1
                }
                EnumChildWindows(h, Some(collect), &mut values as *mut _ as _);
                let path_ok = values.iter().any(|s| s.contains(&*dest.to_string_lossy()));
                let file_ok = values.iter().any(|s| s == "untouched.txt");
                eprintln!("path {path_ok} filename {file_ok}");
                ok = sent && path_ok && file_ok;
                PostMessageW(h, WM_CLOSE, 0, 0);
                break;
            }
            thread::sleep(Duration::from_millis(300));
            let _ = child.kill();
            let _ = child.wait();
            assert!(ok);
        }
    }
}

#[test]
#[ignore = "Opens a temporary Explorer window"]
fn explorer_navigation() {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let result = shell(
        r#"$s=New-Object -ComObject Shell.Application
 $before=@($s.Windows()|ForEach-Object {$_.HWND})
 $s.Explore($env:BASE)
 for($i=0;$i -lt 40;$i++){
 Start-Sleep -Milliseconds 150
 foreach($w in $s.Windows()){
 if($before -notcontains $w.HWND -and $w.Document.Folder.Self.Path -eq $env:BASE){$w.HWND;exit 0}
 }
 }
 exit 1"#,
    )
    .env("BASE", &root)
    .output()
    .unwrap();
    let hwnd = String::from_utf8_lossy(&result.stdout)
        .trim()
        .parse::<usize>()
        .unwrap() as HWND;
    let dest = root.join("src");
    let ok = unsafe { Target::detect(hwnd).is_some_and(|t| !t.dialog && t.go(&dest)) };
    thread::sleep(Duration::from_millis(650));
    let check=shell(r#"$w=@((New-Object -ComObject Shell.Application).Windows()|Where-Object {$_.HWND -eq [long]$env:TEST_HWND})
 if($w.Count -ne 1){exit 2}
 $path=$w[0].Document.Folder.Self.Path
 if($path -eq $env:DEST -or $path -eq $env:BASE){$w[0].Quit()}
 if($path -ne $env:DEST){exit 1}"#).env("TEST_HWND",(hwnd as usize).to_string()).env("BASE",&root).env("DEST",dest).status().unwrap();
    assert!(ok && check.success());
}

pub fn current_folder(hwnd: HWND) -> mpsc::Receiver<PathBuf> {
    let id = hwnd as usize;
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        if unsafe { class(id as HWND) } == winrust::ROOT {
            if let Some(path) = unsafe { winrust::folder(id as HWND) } {
                let _ = tx.send(path);
            }
            return;
        }
        if let Ok(out) = shell(include_str!("tab.ps1"))
            .env("RUSTARY_ACTION", "read")
            .env("RUSTARY_HWND", id.to_string())
            .output()
        {
            if out.status.success() {
                let path = PathBuf::from(String::from_utf8_lossy(&out.stdout).trim_end());
                if path.is_absolute() && path.is_dir() {
                    let _ = tx.send(path);
                }
            }
        }
    });
    rx
}

type LocalItems = mpsc::Receiver<(PathBuf, Vec<rustary::Entry>)>;
fn shallow(path: &Path) -> Vec<rustary::Entry> {
    std::fs::read_dir(path)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| Some(rustary::Entry::new(e.path(), e.file_type().ok()?.is_dir())))
        .collect()
}
pub fn local_entries(h: HWND) -> LocalItems {
    let folder = current_folder(h);
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        if let Ok(path) = folder.recv() {
            let entries = shallow(&path);
            let _ = tx.send((path, entries));
        }
    });
    rx
}
pub fn list_folder(path: PathBuf) -> LocalItems {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        let entries = shallow(&path);
        let _ = tx.send((path, entries));
    });
    rx
}
#[test]
#[ignore = "Requires running Rustary and an open filesystem Explorer window"]
fn live_folder_suggestion() {
    unsafe {
        let names = open_folders().recv_timeout(Duration::from_secs(6)).unwrap();
        let title = format!("Rustary save test {}", std::process::id());
        let mut child = shell(
            r#"Add-Type -AssemblyName System.Windows.Forms
 $d=New-Object System.Windows.Forms.SaveFileDialog
 $d.Title=$env:TITLE
 $d.InitialDirectory=$env:BASE
 $d.FileName='untouched.txt'
 $null=$d.ShowDialog()"#,
        )
        .env("TITLE", &title)
        .env("BASE", env!("CARGO_MANIFEST_DIR"))
        .spawn()
        .unwrap();
        let mut ok = false;
        for _ in 0..60 {
            thread::sleep(Duration::from_millis(100));
            let h = FindWindowW(wide("#32770").as_ptr(), wide(&title).as_ptr());
            if h.is_null() {
                continue;
            }
            let bar = FindWindowW(wide("RustaryFolderBar").as_ptr(), null());
            if bar.is_null() {
                continue;
            }
            let button = GetDlgItem(bar, 20);
            if IsWindowVisible(button) == 0 || GetForegroundWindow() != h {
                continue;
            }
            let mut label = [0u16; 512];
            let n = GetWindowTextW(button, label.as_mut_ptr(), 512);
            let caption = String::from_utf16_lossy(&label[..n as usize]);
            let Some(dest) = names.entries.iter().find(|e| {
                e.path
                    .file_name()
                    .is_some_and(|s| s.to_string_lossy() == caption)
            }) else {
                continue;
            };
            if dest.path == PathBuf::from(env!("CARGO_MANIFEST_DIR")) {
                continue;
            }
            PostMessageW(button, BM_CLICK, 0, 0);
            thread::sleep(Duration::from_millis(1000));
            let mut values = Vec::<String>::new();
            unsafe extern "system" fn collect(h: HWND, l: LPARAM) -> i32 {
                let mut b = [0u16; 1024];
                let mut n = 0;
                SendMessageTimeoutW(
                    h,
                    WM_GETTEXT,
                    1024,
                    b.as_mut_ptr() as _,
                    SMTO_ABORTIFHUNG,
                    100,
                    &mut n,
                );
                if n > 0 && n < 1024 {
                    (*(l as *mut Vec<String>)).push(String::from_utf16_lossy(&b[..n]));
                }
                1
            }
            EnumChildWindows(h, Some(collect), &mut values as *mut _ as _);
            let path_ok = values
                .iter()
                .any(|s| s.contains(&*dest.path.to_string_lossy()));
            let file_ok = values.iter().any(|s| s == "untouched.txt");
            eprintln!("Clicked folder suggestion. Location matched {path_ok}, filename retained {file_ok}");
            ok = path_ok && file_ok;
            break;
        }
        let h = FindWindowW(wide("#32770").as_ptr(), wide(&title).as_ptr());
        if !h.is_null() {
            PostMessageW(h, WM_CLOSE, 0, 0);
        }
        thread::sleep(Duration::from_millis(300));
        let _ = child.kill();
        let _ = child.wait();
        assert!(ok);
    }
}
