//! Source loading, module resolution, and `.vspep` project metadata.

use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use crate::ast::Program;
use crate::parser::parse_source;

#[derive(Debug, Clone)]
pub struct ProjectMeta {
    pub name: String,
    pub entry: PathBuf,
    pub root: PathBuf,
    pub version: String,
    pub scripts: Vec<String>,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone)]
pub struct LoadedProgram {
    pub program: Program,
    pub files: Vec<PathBuf>,
    pub meta: Option<ProjectMeta>,
}

fn strip_quotes(s: &str) -> String {
    let t = s.trim();
    if (t.starts_with('"') && t.ends_with('"') && t.len() >= 2) || (t.starts_with('\'') && t.ends_with('\'') && t.len() >= 2) {
        t[1..t.len() - 1].to_string()
    } else {
        t.to_string()
    }
}

/// Parse a Vesper Engine `.vspep` project file. The format is a small INI-like text file.
pub fn parse_vspep(path: &Path) -> Result<ProjectMeta, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("cannot read project {}: {}", path.display(), e))?;
    let root = path.parent().unwrap_or(Path::new(".")).to_path_buf();
    let mut section = String::new();
    let mut name = path.file_stem().and_then(|s| s.to_str()).unwrap_or("Vesper Project").to_string();
    let mut entry: Option<String> = None;
    let mut version = "0.1.0".to_string();
    let mut scripts: Vec<String> = vec![];
    let mut width = 1280u32;
    let mut height = 720u32;
    for raw in text.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') || line.starts_with("//") {
            continue;
        }
        if line.starts_with('[') && line.ends_with(']') {
            section = line[1..line.len() - 1].trim().to_lowercase();
            continue;
        }
        if let Some(eq) = line.find('=') {
            let key = line[..eq].trim().to_lowercase();
            let value = line[eq + 1..].trim();
            match (section.as_str(), key.as_str()) {
                ("project", "name") => name = strip_quotes(value),
                ("project", "entry") => entry = Some(strip_quotes(value)),
                ("project", "version") => version = strip_quotes(value),
                ("project", "scripts") => {
                    let v = value.trim_start_matches('[').trim_end_matches(']');
                    for p in v.split(',') {
                        let q = strip_quotes(p.trim());
                        if !q.is_empty() { scripts.push(q); }
                    }
                }
                ("window", "width") => width = value.parse().unwrap_or(1280),
                ("window", "height") => height = value.parse().unwrap_or(720),
                _ => {}
            }
        }
    }
    let entry_rel = entry.unwrap_or_else(|| {
        // Fall back to src/main.vsp, main.vsp, or the first .vsp file.
        for cand in ["src/main.vsp", "main.vsp", "src/Main.vsp"] {
            if root.join(cand).exists() { return cand.to_string(); }
        }
        "main.vsp".to_string()
    });
    let entry_path = {
        let p = Path::new(&entry_rel);
        if p.is_absolute() { p.to_path_buf() } else { root.join(p) }
    };
    Ok(ProjectMeta { name, entry: entry_path, root, version, scripts, width, height })
}

/// Resolve an entry path. Supports `.vsp`, `.vspep`, and `.rs` (Rust migration mode).
pub fn resolve_entry(input: &Path) -> Result<(PathBuf, Option<ProjectMeta>, bool), String> {
    let ext = input.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    match ext.as_str() {
        "vspep" => {
            let meta = parse_vspep(input)?;
            if !meta.entry.exists() {
                return Err(format!("project '{}' points to a missing entry file: {}", input.display(), meta.entry.display()));
            }
            Ok((meta.entry.clone(), Some(meta), false))
        }
        "vsp" => Ok((input.to_path_buf(), None, false)),
        "rs" => Ok((input.to_path_buf(), None, true)),
        "" => {
            // Try project file with same stem, or add .vsp.
            let vspep = input.with_extension("vspep");
            let vsp = input.with_extension("vsp");
            if vspep.exists() {
                let meta = parse_vspep(&vspep)?;
                return Ok((meta.entry.clone(), Some(meta), false));
            }
            if vsp.exists() {
                return Ok((vsp, None, false));
            }
            Err(format!("cannot find '{}' or '{}'", vsp.display(), vspep.display()))
        }
        _ => Err(format!("unsupported entry file extension '.{}' (expected .vsp, .vspep, or .rs in migration mode)", ext)),
    }
}

pub fn stdlib_dirs() -> Vec<PathBuf> {
    let mut dirs = vec![];
    if let Ok(p) = std::env::var("VSP_STDLIB") {
        dirs.push(PathBuf::from(p));
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(d) = exe.parent() {
            dirs.push(d.join("stdlib"));
            dirs.push(d.join("../stdlib"));
            dirs.push(d.join("../share/vesper/stdlib"));
            dirs.push(d.join("../../stdlib"));
            dirs.push(d.join("../../../stdlib"));
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        dirs.push(cwd.join("stdlib"));
        dirs.push(cwd.join("../stdlib"));
    }
    dirs
}

fn resolve_import(import: &str, current_dir: &Path, search: &[PathBuf]) -> Option<PathBuf> {
    let imp = Path::new(import);
    let candidates: Vec<PathBuf> = if imp.is_absolute() {
        vec![imp.to_path_buf()]
    } else {
        let mut v = vec![current_dir.join(imp)];
        for d in search {
            v.push(d.join(imp));
            v.push(d.join("stdlib").join(imp));
        }
        if !imp.extension().is_some() {
            v.push(current_dir.join(format!("{}.vsp", import)));
        }
        v
    };
    for c in candidates {
        if c.is_file() {
            return fs::canonicalize(&c).ok().or(Some(c));
        }
    }
    None
}

pub fn load_program(input: &Path, migration: bool) -> Result<LoadedProgram, String> {
    let (entry, meta, is_rs) = match resolve_entry(input) {
        Ok(v) => v,
        Err(e) => return Err(e),
    };
    let entry = fs::canonicalize(&entry).unwrap_or(entry);
    let mut search = stdlib_dirs();
    if let Some(m) = &meta {
        search.insert(0, m.root.clone());
        search.push(m.root.join("src"));
    }
    if let Some(parent) = entry.parent() {
        search.insert(0, parent.to_path_buf());
    }
    let migration = migration || is_rs;
    let mut visited: HashSet<PathBuf> = HashSet::new();
    let mut merged = Program { imports: vec![], items: vec![], stmts: vec![] };
    let mut files = vec![];
    load_recursive(&entry, &search, migration, &mut visited, &mut merged, &mut files)?;
    Ok(LoadedProgram { program: merged, files, meta })
}

fn load_recursive(path: &Path, search: &[PathBuf], migration: bool, visited: &mut HashSet<PathBuf>, merged: &mut Program, files: &mut Vec<PathBuf>) -> Result<(), String> {
    let canon = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    if visited.contains(&canon) {
        return Ok(());
    }
    visited.insert(canon.clone());
    let raw = fs::read_to_string(&canon).map_err(|e| format!("cannot read {}: {}", canon.display(), e))?;
    let ext = canon.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
    let source = if ext == "rs" || migration && ext == "rs" {
        crate::migrate::rust_to_vesper(&raw)
    } else {
        raw
    };
    let program = parse_source(&source).map_err(|e| format!("{}:{}:{}: parse error: {}", canon.display(), e.line, e.col, e.message))?;
    let dir = canon.parent().unwrap_or(Path::new(".")).to_path_buf();
    for (imp, line) in &program.imports {
        let target = resolve_import(imp, &dir, search).ok_or_else(|| format!("{}:{}: cannot find imported module '{}'", canon.display(), line, imp))?;
        load_recursive(&target, search, false, visited, merged, files)?;
    }
    files.push(canon);
    merged.items.extend(program.items);
    merged.stmts.extend(program.stmts);
    Ok(())
}

/// A small Rust-to-Vesper migration translator. It handles common starter patterns,
/// not arbitrary Rust crates. Unsupported Rust is left in place and reported by the parser.
pub fn migrate_rust(source: &str) -> String {
    crate::migrate::rust_to_vesper(source)
}
