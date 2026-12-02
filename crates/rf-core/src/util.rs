use anyhow::{bail, Context, Result};
use std::fs;
use std::path::{Path, PathBuf};

/// Locate an executable on PATH.
pub fn which(bin: &str) -> Option<PathBuf> {
    let path = std::env::var_os("PATH")?;
    std::env::split_paths(&path)
        .map(|dir| dir.join(bin))
        .find(|p| p.is_file())
}

/// Directory names never copied into a paper / data snapshot.
const SKIP_DIRS: &[&str] = &[
    ".git",
    ".hg",
    ".svn",
    "node_modules",
    "target",
    "__pycache__",
    ".ipynb_checkpoints",
    "paper_rf_runs",
    ".venv",
    "venv",
];

/// LaTeX build products not worth copying.
const SKIP_EXT: &[&str] = &[
    "aux", "log", "out", "toc", "fls", "fdb_latexmk", "synctex.gz", "bbl", "blg", "nav", "snm",
];

const MAX_FILE: u64 = 100 * 1024 * 1024;
const MAX_TOTAL: u64 = 2 * 1024 * 1024 * 1024;

/// Copy a directory tree, skipping VCS folders, build products and huge files.
/// Returns the number of bytes copied.
pub fn copy_tree(src: &Path, dst: &Path) -> Result<u64> {
    let mut total = 0u64;
    copy_tree_inner(src, dst, &mut total)?;
    Ok(total)
}

fn copy_tree_inner(src: &Path, dst: &Path, total: &mut u64) -> Result<()> {
    fs::create_dir_all(dst).with_context(|| format!("create {}", dst.display()))?;
    for entry in fs::read_dir(src).with_context(|| format!("read {}", src.display()))? {
        let entry = entry?;
        let name = entry.file_name();
        let name_s = name.to_string_lossy();
        let ft = entry.file_type()?;
        let from = entry.path();
        let to = dst.join(&name);
        if ft.is_dir() {
            if SKIP_DIRS.contains(&name_s.as_ref()) {
                continue;
            }
            copy_tree_inner(&from, &to, total)?;
        } else if ft.is_file() || ft.is_symlink() {
            if SKIP_EXT.iter().any(|e| name_s.ends_with(&format!(".{e}"))) {
                continue;
            }
            let meta = fs::metadata(&from);
            let Ok(meta) = meta else { continue };
            if !meta.is_file() || meta.len() > MAX_FILE {
                continue;
            }
            *total += meta.len();
            if *total > MAX_TOTAL {
                bail!(
                    "{} is larger than 2 GB; point the draft at a dedicated paper folder",
                    src.display()
                );
            }
            fs::copy(&from, &to)
                .with_context(|| format!("copy {} -> {}", from.display(), to.display()))?;
        }
    }
    Ok(())
}

/// Make every file under `dir` read-only (best effort).
pub fn make_read_only(dir: &Path) {
    fn walk(p: &Path) {
        if let Ok(rd) = fs::read_dir(p) {
            for e in rd.flatten() {
                let path = e.path();
                if path.is_dir() {
                    walk(&path);
                } else if let Ok(meta) = fs::metadata(&path) {
                    let mut perm = meta.permissions();
                    perm.set_readonly(true);
                    let _ = fs::set_permissions(&path, perm);
                }
            }
        }
    }
    walk(dir);
}

/// Shorten text for log lines, respecting char boundaries.
pub fn clip(s: &str, max_chars: usize) -> String {
    let s = s.trim();
    if s.chars().count() <= max_chars {
        return s.to_string();
    }
    let mut out: String = s.chars().take(max_chars).collect();
    out.push('…');
    out
}

/// First line of `s`, clipped.
pub fn first_line(s: &str, max_chars: usize) -> String {
    clip(s.lines().find(|l| !l.trim().is_empty()).unwrap_or(""), max_chars)
}

pub fn slug(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        if c.is_alphanumeric() {
            out.extend(c.to_lowercase());
        } else if !out.ends_with('-') {
            out.push('-');
        }
    }
    let out = out.trim_matches('-').to_string();
    let out: String = out.chars().take(40).collect();
    if out.is_empty() {
        "paper".into()
    } else {
        out
    }
}

pub fn read_to_string_lossy(p: &Path) -> Option<String> {
    fs::read(p).ok().map(|b| String::from_utf8_lossy(&b).into_owned())
}

/// Extract the first JSON object from free text: a ```json fenced block, or the
/// outermost {...} span.
pub fn extract_json_object(text: &str) -> Option<serde_json::Value> {
    if let Some(start) = text.find("```json") {
        let rest = &text[start + 7..];
        if let Some(end) = rest.find("```") {
            if let Ok(v) = serde_json::from_str(rest[..end].trim()) {
                return Some(v);
            }
        }
    }
    let start = text.find('{')?;
    let end = text.rfind('}')?;
    if end <= start {
        return None;
    }
    serde_json::from_str(&text[start..=end]).ok()
}
