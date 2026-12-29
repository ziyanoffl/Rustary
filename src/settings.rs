use std::{
    env, fs,
    path::{Path, PathBuf},
};
pub fn file() -> PathBuf {
    PathBuf::from(env::var_os("LOCALAPPDATA").unwrap_or_default()).join("Rustary/settings.txt")
}
pub const DEFAULTS: &str =
    ".git\n.svn\n.hg\nnode_modules\n__pycache__\n$Recycle.Bin\nSystem Volume Information\n.venv\n";
pub fn defaults() -> String {
    let mut s = String::new();
    for root in crate::default_roots() {
        s += &format!("+{}\n", root.display());
    }
    for name in DEFAULTS.lines() {
        s += &format!("-{name}\n");
    }
    s
}
pub fn config() -> String {
    fs::read_to_string(file()).unwrap_or_else(|_| defaults())
}
pub fn excludes() -> Vec<PathBuf> {
    config()
        .lines()
        .filter_map(|l| l.strip_prefix('-'))
        .filter(|s| !s.is_empty())
        .map(|s| PathBuf::from(s.to_lowercase()))
        .collect()
}
pub fn excluded(p: &Path, items: &[PathBuf]) -> bool {
    let path = PathBuf::from(p.to_string_lossy().to_lowercase());
    items.iter().any(|item| {
        if item.is_absolute() {
            path.starts_with(item)
        } else {
            path.iter().any(|c| c == item.as_os_str())
        }
    })
}
#[test]
fn boundaries() {
    let rules = vec![PathBuf::from("node_modules"), PathBuf::from(r"c:\private")];
    assert!(excluded(Path::new(r"C:\Private\child"), &rules));
    assert!(excluded(Path::new(r"D:\NODE_MODULES\x"), &rules));
    assert!(!excluded(Path::new(r"C:\private2"), &rules));
}
