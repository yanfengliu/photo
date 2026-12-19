//! Enforces the 1000 LOC hard ceiling across `src/` and `crates/**/src/`.

use std::fs;
use std::path::{Path, PathBuf};

const HARD_LOC_CAP: usize = 1000;

fn collect_rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let entries = fs::read_dir(dir)
        .unwrap_or_else(|err| panic!("failed to read directory {}: {err}", dir.display()));
    for entry in entries {
        let path = entry
            .unwrap_or_else(|err| panic!("failed to read dir entry in {}: {err}", dir.display()))
            .path();
        if path.is_dir() {
            collect_rs_files(&path, out);
        } else if path.extension().and_then(|ext| ext.to_str()) == Some("rs") {
            out.push(path);
        }
    }
}

#[test]
fn rust_source_files_stay_within_hard_loc_cap() {
    let repo_root = Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut source_roots = vec![repo_root.join("src")];

    let crates_dir = repo_root.join("crates");
    assert!(
        crates_dir.is_dir(),
        "expected crates/ directory at {}",
        crates_dir.display()
    );
    let crate_entries =
        fs::read_dir(&crates_dir).unwrap_or_else(|err| panic!("failed to read crates/: {err}"));
    for entry in crate_entries {
        let crate_src = entry
            .unwrap_or_else(|err| panic!("failed to read crates/ entry: {err}"))
            .path()
            .join("src");
        if crate_src.is_dir() {
            source_roots.push(crate_src);
        }
    }

    let mut files = Vec::new();
    for root in &source_roots {
        collect_rs_files(root, &mut files);
    }
    files.sort();
    assert!(
        !files.is_empty(),
        "expected Rust source files under src/ and crates/**/src/"
    );

    let mut violations = Vec::new();
    for path in files {
        let content = fs::read_to_string(&path)
            .unwrap_or_else(|err| panic!("failed to read {}: {err}", path.display()));
        let loc = content.lines().count();
        if loc > HARD_LOC_CAP {
            let rel = path
                .strip_prefix(repo_root)
                .unwrap_or(&path)
                .to_string_lossy()
                .replace('\\', "/");
            violations.push(format!("{rel}: {loc} LOC exceeds hard cap {HARD_LOC_CAP}"));
        }
    }

    assert!(
        violations.is_empty(),
        "Rust files exceeding hard LOC cap:\n{}",
        violations.join("\n")
    );
}
