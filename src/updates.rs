use crate::{scan, settings, Entry, Index};
use notify::{event::ModifyKind, EventKind};
use std::{
    collections::HashSet,
    os::windows::fs::MetadataExt,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::{Duration, Instant},
};
#[derive(Default)]
struct Pending {
    paths: HashSet<PathBuf>,
    recovery: bool,
    since: Option<Instant>,
}
#[derive(Default, Clone)]
pub struct Changes(Arc<Mutex<Pending>>);
pub enum Batch {
    Recover,
    Paths(Vec<PathBuf>),
}
impl Changes {
    pub fn record(&self, event: notify::Result<notify::Event>, excluded: &[PathBuf]) {
        let mut p = self.0.lock().unwrap_or_else(|e| e.into_inner());
        match event {
            Ok(e) if e.need_rescan() => p.recovery = true,
            Ok(e)
                if matches!(
                    e.kind,
                    EventKind::Create(_)
                        | EventKind::Remove(_)
                        | EventKind::Modify(ModifyKind::Name(_))
                        | EventKind::Any
                ) =>
            {
                if e.paths.is_empty() {
                    p.recovery = true;
                }
                for path in e.paths {
                    if !settings::excluded(&path, excluded) && !p.recovery {
                        p.paths.insert(path);
                    }
                    if p.paths.len() > 4096 {
                        p.paths.clear();
                        p.recovery = true;
                    }
                }
            }
            Err(_) => p.recovery = true,
            _ => return,
        }
        if p.recovery || !p.paths.is_empty() {
            p.since.get_or_insert_with(Instant::now);
        }
    }
    pub fn take(&self) -> Option<Batch> {
        let mut p = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if p.since?.elapsed() < Duration::from_millis(160) {
            return None;
        }
        let batch = std::mem::take(&mut *p);
        Some(if batch.recovery {
            Batch::Recover
        } else {
            Batch::Paths(batch.paths.into_iter().collect())
        })
    }
}
pub struct Delta {
    prefixes: Vec<Vec<u8>>,
    add: Vec<Entry>,
}
fn under(path: &[u8], root: &[u8]) -> bool {
    path.strip_prefix(root)
        .is_some_and(|tail| tail.is_empty() || matches!(tail.first(), Some(b'\\' | b'/')))
}
fn key(p: &Path) -> Vec<u8> {
    let mut b = p.as_os_str().as_encoded_bytes().to_vec();
    for c in &mut b {
        if *c == b'/' {
            *c = b'\\'
        }
    }
    b
}
impl Delta {
    pub fn collect(mut paths: Vec<PathBuf>) -> Self {
        paths.sort_by_key(|p| p.components().count());
        let mut prefixes: Vec<Vec<u8>> = Vec::new();
        let mut add = vec![];
        let rules = settings::excludes();
        for path in paths {
            let k = key(&path);
            if prefixes.iter().any(|parent| under(&k, parent)) {
                continue;
            }
            prefixes.push(k);
            if settings::excluded(&path, &rules) {
                continue;
            }
            let Ok(meta) = std::fs::symlink_metadata(&path) else {
                continue;
            };
            if meta.is_dir() && meta.file_attributes() & 0x400 == 0 {
                add.extend(scan(vec![path.clone()]).entries);
            }
            add.push(Entry::new(path, meta.is_dir()));
        }
        Self { prefixes, add }
    }
    pub fn apply(self, index: &mut Index) {
        // Check exact names and directory boundaries. "src" must not match "src2".
        let prefixes: HashSet<_> = self.prefixes.into_iter().collect();
        let small = prefixes.len() <= 8;
        index.entries.retain(|entry| {
            let raw = entry.path.as_os_str().as_encoded_bytes();
            let normalized;
            let path = if raw.contains(&b'/') {
                normalized = key(&entry.path);
                normalized.as_slice()
            } else {
                raw
            };
            if small {
                return !prefixes.iter().any(|p| under(path, p));
            }
            !prefixes.contains(path)
                && !path
                    .iter()
                    .enumerate()
                    .any(|(i, b)| *b == b'\\' && prefixes.contains(&path[..i]))
        });
        index.entries.extend(self.add);
    }
}
#[test]
fn folder_rename_and_remove() {
    let root = std::env::temp_dir().join(format!(
        "rustary-test-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir(&root).unwrap();
    let a = root.join("src");
    let b = root.join("src2");
    let c = root.join("renamed");
    std::fs::create_dir(&a).unwrap();
    std::fs::create_dir(&b).unwrap();
    let mut idx = scan(vec![root.clone()]);
    let file = a.join("readme.md");
    std::fs::write(&file, b"").unwrap();
    Delta::collect(vec![file.clone()]).apply(&mut idx);
    assert_eq!(idx.entries.len(), 3);
    std::fs::rename(&a, &c).unwrap();
    Delta::collect(vec![a, c.clone(), c.join("readme.md")]).apply(&mut idx);
    assert_eq!(idx.entries.len(), 3);
    assert!(idx.entries.iter().any(|e| e.path == c.join("readme.md")));
    std::fs::remove_file(c.join("readme.md")).unwrap();
    std::fs::remove_dir(&c).unwrap();
    Delta::collect(vec![c]).apply(&mut idx);
    assert_eq!(idx.entries.len(), 1);
    assert_eq!(idx.entries[0].path, b);
    std::fs::remove_dir(b).unwrap();
    std::fs::remove_dir(root).unwrap();
}
