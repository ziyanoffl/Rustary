use std::{env, fs, os::windows::fs::MetadataExt, path::PathBuf};

pub mod settings;
pub struct Entry {
    pub path: PathBuf,
    name: String,
    parent: std::sync::Arc<str>,
    dir: bool,
}

impl Entry {
    pub fn new(path: PathBuf, dir: bool) -> Self {
        let parent = path
            .parent()
            .unwrap_or(std::path::Path::new(""))
            .to_string_lossy()
            .to_lowercase();
        Self::with_parent(path, dir, parent.into())
    }
    fn with_parent(path: PathBuf, dir: bool, parent: std::sync::Arc<str>) -> Self {
        let name = path
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .to_lowercase();
        Self {
            path,
            name,
            parent,
            dir,
        }
    }
    pub fn kind(&self) -> char {
        if self.dir {
            'D'
        } else if [".exe", ".lnk", ".appref-ms"]
            .iter()
            .any(|s| self.name.ends_with(s))
        {
            'A'
        } else {
            'F'
        }
    }
    fn accepts(&self, kind: &str) -> bool {
        let extensions = match kind {
            "app" => return self.kind() == 'A',
            "regular" => return self.kind() == 'F',
            "folder" => return self.dir,
            "file" => return !self.dir,
            "doc" => "txt md pdf doc docx xls xlsx ppt pptx rtf odt csv",
            "pic" => "jpg jpeg png bmp gif webp svg heic tif tiff",
            "audio" => "wav mp3 flac aac m4a ogg opus",
            "video" => "avi mp4 mov mkv webm wmv m4v",
            _ => return false,
        };
        !self.dir
            && self
                .name
                .rsplit_once('.')
                .is_some_and(|(_, ext)| extensions.split_whitespace().any(|e| e == ext))
    }
}

pub fn roots() -> Vec<PathBuf> {
    let args: Vec<PathBuf> = env::args_os().skip(1).map(PathBuf::from).collect();
    if !args.is_empty() {
        return args;
    }
    settings::config()
        .lines()
        .filter_map(|l| l.strip_prefix('+'))
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
        .collect()
}
pub fn default_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    {
        if let Some(home) = env::var_os("USERPROFILE") {
            for sub in ["Desktop", "Documents", "Downloads"] {
                roots.push(PathBuf::from(&home).join(sub));
            }
        }
        for var in ["APPDATA", "PROGRAMDATA"] {
            if let Some(p) = env::var_os(var) {
                roots.push(PathBuf::from(p).join(r"Microsoft\Windows\Start Menu\Programs"));
            }
        }
        roots.retain(|p| p.is_dir());
    }
    roots
}

#[derive(Default)]
pub struct Index {
    pub entries: Vec<Entry>,
    pub skipped: usize,
}

pub fn scan(mut pending: Vec<PathBuf>) -> Index {
    let mut idx = Index::default();
    let exclude = settings::excludes();
    let mut visited = std::collections::HashSet::new();
    while let Some(folder) = pending.pop() {
        if settings::excluded(&folder, &exclude) || !visited.insert(folder.clone()) {
            continue;
        }
        let parent: std::sync::Arc<str> = folder.to_string_lossy().to_lowercase().into();
        let Ok(children) = fs::read_dir(folder) else {
            idx.skipped += 1;
            continue;
        };
        for result in children {
            let Ok(child) = result else {
                idx.skipped += 1;
                continue;
            };
            let Ok(meta) = child.metadata() else {
                idx.skipped += 1;
                continue;
            };
            let path = child.path();
            if meta.is_dir() && settings::excluded(&path, &exclude) {
                continue;
            }
            if meta.is_dir() && meta.file_attributes() & 0x400 == 0 {
                pending.push(path.clone());
            }
            idx.entries
                .push(Entry::with_parent(path, meta.is_dir(), parent.clone()));
        }
    }
    idx
}

fn score(name: &str, term: &str) -> Option<usize> {
    if name == term {
        return Some(0);
    }
    if name.starts_with(term) {
        return Some(1);
    }
    if let Some(pos) = name.find(term) {
        return Some(10 + pos.min(100));
    }
    let mut iter = name.chars().enumerate();
    let mut end = 0;
    for c in term.chars() {
        end = iter.find(|(_, x)| *x == c)?.0;
    }
    Some(200 + end)
}

pub fn search(idx: &Index, q: &str, limit: usize) -> Vec<usize> {
    search_in(idx, q, limit, None)
}

pub fn search_in(
    idx: &Index,
    q: &str,
    limit: usize,
    context: Option<&std::path::Path>,
) -> Vec<usize> {
    let query = q.to_lowercase().replace('：', ":");
    let (mut filters, mut parents, mut words) = (vec![], vec![], vec![]);
    for part in query.split_whitespace() {
        if let Some(
            k @ ("app" | "regular" | "folder" | "file" | "pic" | "doc" | "audio" | "video"),
        ) = part.strip_suffix(':')
        {
            filters.push(k);
            continue;
        }
        let mut pieces = part.rsplit('\\');
        let word = pieces.next().unwrap();
        if !word.is_empty() {
            words.push(word)
        }
        parents.extend(pieces.filter(|p| !p.is_empty()));
    }
    let np = system_notepad();
    let prefer_np = matches!(
        query.trim(),
        "notepad" | "notepad.exe" | "app: notepad" | "app: notepad.exe"
    );
    let mut hits: Vec<_> = idx
        .entries
        .iter()
        .enumerate()
        .filter_map(|(i, e)| {
            if !filters.iter().all(|k| e.accepts(k))
                || !parents.iter().all(|p| e.parent.contains(p))
            {
                return None;
            }
            let rank = words
                .iter()
                .try_fold(0usize, |sum, w| Some(sum + score(&e.name, w)?))?;
            let rank = rank * 2 + usize::from(e.kind() != 'A');
            Some((
                context.is_some() && e.path.parent() != context,
                (prefer_np && e.path != np, rank),
                e.name.len(),
                &e.name,
                &e.path,
                i,
            ))
        })
        .collect();
    if hits.len() > limit {
        hits.select_nth_unstable(limit);
        hits.truncate(limit);
    }
    hits.sort_unstable();
    hits.into_iter().map(|h| h.5).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> Index {
        Index {
            entries: [
                (r"C:\Windows\notepad.exe", false),
                (r"D:\My Documents\Photo.jpg", false),
                (r"D:\Apps\Visual Studio", true),
                (r"D:\Apps\vs", false),
            ]
            .into_iter()
            .map(|(p, d)| Entry::new(p.into(), d))
            .collect(),
            skipped: 0,
        }
    }
    #[test]
    fn paths() {
        for q in [r"win\note", r"win\ note", r"note win\"] {
            assert_eq!(search(&fixture(), q, 5), [0]);
        }
        for q in [r"photo doc\my\", r"my\doc\photo", r"d:\photo"] {
            assert_eq!(search(&fixture(), q, 5), [1]);
        }
    }
    #[test]
    fn ranking() {
        assert_eq!(search(&fixture(), "VS", 5), [3, 2]);
        assert_eq!(search(&fixture(), "vs", 1), [3]);
    }
    #[test]
    fn filters() {
        for (q, ids) in [
            ("folder: vs", vec![2]),
            ("file: vs", vec![3]),
            ("photo pic:", vec![1]),
            ("doc: photo", vec![]),
        ] {
            assert_eq!(search(&fixture(), q, 5), ids);
        }
    }
    #[test]
    fn unicode() {
        assert!(score("東京の写真", "東写").is_some());
    }
}

#[test]
fn prefer_active_folder() {
    let idx = Index {
        entries: vec![
            Entry::new(r"C:\other\note".into(), false),
            Entry::new(r"C:\work\notes".into(), false),
        ],
        skipped: 0,
    };
    assert_eq!(
        search_in(&idx, "note", 10, Some(std::path::Path::new(r"C:\work"))),
        [1, 0]
    );
}

#[test]
fn launcher_filters() {
    let idx = Index {
        entries: vec![
            Entry::new("Calculator.lnk".into(), false),
            Entry::new("readme.md".into(), false),
            Entry::new("Folder".into(), true),
        ],
        skipped: 0,
    };
    for (k, i) in [("app:", 0), ("regular:", 1), ("folder:", 2)] {
        assert_eq!(search(&idx, k, 10), [i]);
    }
}

pub fn system_notepad() -> PathBuf {
    PathBuf::from(env::var_os("SystemRoot").unwrap_or_else(|| "C:/Windows".into()))
        .join("System32")
        .join("notepad.exe")
}
pub fn desktop_scan(roots: Vec<PathBuf>) -> Index {
    let mut idx = scan(roots);
    let exe = system_notepad();
    if exe.is_file()
        && !settings::excluded(&exe, &settings::excludes())
        && !idx.entries.iter().any(|e| e.path == exe)
    {
        idx.entries.push(Entry::new(exe, false));
    }
    idx
}
#[test]
fn genuine_notepad_first() {
    let mut idx = desktop_scan(vec![]);
    idx.entries.push(Entry::new("Notepad++.lnk".into(), false));
    idx.entries.push(Entry::new("Notepad.exe".into(), false));
    assert_eq!(
        idx.entries[search(&idx, "notepad", 1)[0]].path,
        system_notepad()
    );
}
pub mod updates;
