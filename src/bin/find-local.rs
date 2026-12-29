use rustary::{scan, search};
fn main() {
    let mut args = std::env::args_os().skip(1);
    let Some(root) = args.next() else {
        eprintln!("Usage: find-local <folder> <query>");
        std::process::exit(2)
    };
    let t = std::time::Instant::now();
    let idx = scan(vec![root.into()]);
    let elapsed = t.elapsed();
    let q = args
        .map(|w| w.to_string_lossy().into_owned())
        .collect::<Vec<_>>()
        .join(" ");
    let hits = search(&idx, &q, 50);
    eprintln!(
        "{} entries, {} skipped, scan {:?}, query {:?}",
        idx.entries.len(),
        idx.skipped,
        elapsed,
        t.elapsed() - elapsed
    );
    for i in hits {
        println!("{}", idx.entries[i].path.display());
    }
    if idx.entries.is_empty() && idx.skipped > 0 {
        std::process::exit(1);
    }
}
