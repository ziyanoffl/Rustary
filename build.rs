use std::{env, path::PathBuf, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=assets/rustary.ico");
    println!("cargo:rerun-if-changed=assets/icon.rc");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut rc = PathBuf::from("rc.exe");
    if let Some(base) = env::var_os("ProgramFiles(x86)") {
        let mut tools = std::fs::read_dir(PathBuf::from(base).join("Windows Kits/10/bin"))
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path().join("x64/rc.exe"))
            .filter(|p| p.is_file())
            .collect::<Vec<_>>();
        tools.sort();
        if let Some(p) = tools.pop() {
            rc = p;
        }
    }
    let dest = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("rustary.res");
    let status = Command::new(rc)
        .args(["/nologo", "/fo"])
        .arg(&dest)
        .arg("assets/icon.rc")
        .status()
        .expect("Install the Windows SDK resource compiler");
    assert!(status.success());
    println!("cargo:rustc-link-arg-bin=rustary={}", dest.display());
}
