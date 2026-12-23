//! Native backend driver: lowers Vesper source to C and invokes Clang to emit machine code.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use crate::codegen::{self, RUNTIME_C, RUNTIME_HEADER, RUNTIME_HTTP_C, RUNTIME_UI_C};
use crate::loader;

pub fn runtime_files() -> [(&'static str, &'static str); 4] {
    [
        ("vesper_runtime.h", RUNTIME_HEADER),
        ("vesper_runtime.c", RUNTIME_C),
        ("vesper_http.c", RUNTIME_HTTP_C),
        ("vesper_ui.c", RUNTIME_UI_C),
    ]
}

pub fn write_runtime(dir: &Path) -> Result<(), String> {
    fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {}", dir.display(), e))?;
    for (name, data) in runtime_files() {
        fs::write(dir.join(name), data).map_err(|e| format!("cannot write {}: {}", dir.join(name).display(), e))?;
    }
    Ok(())
}

pub fn find_clang() -> Option<PathBuf> {
    if let Ok(c) = std::env::var("VSP_CC") {
        if !c.trim().is_empty() {
            return Some(PathBuf::from(c));
        }
    }
    let exe = std::env::current_exe().ok();
    let mut candidates: Vec<PathBuf> = vec![];
    if let Some(dir) = exe.as_ref().and_then(|e| e.parent()) {
        candidates.push(dir.join("clang.exe"));
        candidates.push(dir.join("clang"));
        candidates.push(dir.join("toolchain/bin/clang.exe"));
        candidates.push(dir.join("toolchain/bin/clang"));
        candidates.push(dir.join("llvm/bin/clang.exe"));
        candidates.push(dir.join("llvm/bin/clang"));
    }
    candidates.push(PathBuf::from("clang"));
    candidates.push(PathBuf::from("clang.exe"));
    for c in candidates {
        let ok = Command::new(&c).arg("--version").output().map(|o| o.status.success()).unwrap_or(false);
        if ok {
            return Some(c);
        }
    }
    None
}

pub fn find_zig() -> Option<PathBuf> {
    if let Ok(z) = std::env::var("VSP_ZIG") {
        if !z.trim().is_empty() {
            return Some(PathBuf::from(z));
        }
    }
    let mut candidates: Vec<PathBuf> = vec![];
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            candidates.push(dir.join("zig.exe"));
            candidates.push(dir.join("zig"));
            candidates.push(dir.join("tools/zig/zig.exe"));
            candidates.push(dir.join("tools/bin/zig.exe"));
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        candidates.push(cwd.join("tools/zig/zig.exe"));
        candidates.push(cwd.join("../tools/zig/zig.exe"));
        candidates.push(cwd.join("../../tools/zig/zig.exe"));
        candidates.push(cwd.join("tools/bin/zig.exe"));
    }
    candidates.push(PathBuf::from("zig"));
    candidates.push(PathBuf::from("zig.exe"));
    for c in candidates {
        if Command::new(&c).arg("version").output().map(|o| o.status.success()).unwrap_or(false) {
            return Some(c);
        }
    }
    None
}

/// Cross-compile the generated C and runtime with `zig cc` for another OS/architecture.
pub fn compile_c_with_zig(c_files: &[PathBuf], out_exe: &Path, target: &str, runtime_dir: &Path, opt: &str) -> Result<(), String> {
    let zig = find_zig().ok_or_else(|| "Zig was not found (needed for cross-OS packaging)".to_string())?;
    let mut cmd = Command::new(&zig);
    cmd.arg("cc").arg("-target").arg(target).arg(format!("-O{}", opt)).arg("-std=gnu11").arg("-w").arg("-I").arg(runtime_dir);
    for f in c_files {
        cmd.arg(f);
    }
    cmd.arg("-o").arg(out_exe);
    if target.contains("macos") || target.contains("linux") {
        cmd.arg("-lm");
    }
    if target.contains("linux") {
        cmd.arg("-lpthread");
    }
    let output = cmd.output().map_err(|e| format!("failed to start Zig: {}", e))?;
    if !output.status.success() {
        return Err(format!("zig cc failed for target {}:\n{}{}", target, String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr)));
    }
    if !out_exe.exists() {
        return Err(format!("zig cc produced no binary for target {}", target));
    }
    Ok(())
}

pub fn compile_c_files(c_files: &[PathBuf], extra_include: Option<&Path>, out_exe: &Path, target: Option<&str>, runtime_dir: &Path, opt: &str) -> Result<(), String> {
    let clang = find_clang().ok_or_else(|| "Clang was not found. Install LLVM/Clang (or the Vesper toolchain) and make sure 'clang' is on PATH, or set VSP_CC to the compiler path.".to_string())?;
    let mut cmd = Command::new(&clang);
    cmd.arg(format!("-O{}", opt));
    cmd.arg("-std=gnu11");
    cmd.arg("-w");
    if let Some(t) = target {
        cmd.arg("-target").arg(t);
    }
    if let Some(inc) = extra_include {
        cmd.arg("-I").arg(inc);
    }
    cmd.arg("-I").arg(runtime_dir);
    for f in c_files {
        cmd.arg(f);
    }
    cmd.arg("-o").arg(out_exe);
    let target_os = target.unwrap_or(std::env::consts::OS);
    if target_os.contains("windows") || cfg!(windows) && target.is_none() {
        cmd.args(["-lm", "-lws2_32", "-lwinhttp", "-lshell32", "-luser32", "-lgdi32", "-ladvapi32"]);
    } else if target_os.contains("linux") || target_os.contains("macos") || target_os.contains("darwin") || target.is_some() {
        cmd.args(["-lm", "-lpthread"]);
    }
    if cfg!(target_os = "macos") && target.is_none() {
        cmd.args(["-lm", "-lpthread"]);
    }
    let output = cmd.output().map_err(|e| format!("failed to start Clang: {}", e))?;
    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let stdout = String::from_utf8_lossy(&output.stdout);
        return Err(format!("C backend failed:\n{}{}", stdout, stderr));
    }
    if !out_exe.exists() {
        return Err("Clang reported success but the output binary is missing".to_string());
    }
    Ok(())
}

pub fn generate_c_for(input: &Path, migration: bool) -> Result<(String, loader::LoadedProgram), String> {
    let loaded = loader::load_program(input, migration)?;
    let c = codegen::generate(&loaded.program).map_err(|e| format!("{}:{}: compile error: {}", input.display(), e.line, e.message))?;
    Ok((c, loaded))
}

/// Compile a `.vsp`, `.vspep`, or `.rs` entry to a native executable at `out_exe`.
/// `src_dir` receives app.c and runtime copies; useful for cross-packaging too.
pub fn compile_to_exe(input: &Path, migration: bool, out_exe: &Path, src_dir: &Path, opt: &str, target: Option<&str>) -> Result<loader::LoadedProgram, String> {
    let (c, loaded) = generate_c_for(input, migration)?;
    fs::create_dir_all(src_dir).map_err(|e| format!("cannot create build folder {}: {}", src_dir.display(), e))?;
    write_runtime(src_dir)?;
    let app_c = src_dir.join("app.c");
    fs::write(&app_c, &c).map_err(|e| format!("cannot write generated C: {}", e))?;
    if let Some(parent) = out_exe.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("cannot create output folder: {}", e))?;
    }
    let files = vec![
        app_c,
        src_dir.join("vesper_runtime.c"),
        src_dir.join("vesper_http.c"),
        src_dir.join("vesper_ui.c"),
    ];
    compile_c_files(&files, None, out_exe, target, src_dir, opt)?;
    Ok(loaded)
}

pub fn temp_work_dir(tag: &str) -> PathBuf {
    let base = std::env::temp_dir();
    let pid = std::process::id();
    let nanos = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_nanos()).unwrap_or(0);
    let dir = base.join(format!("vesper-{}-{}-{}", tag, pid, nanos % 1_000_000));
    let _ = fs::create_dir_all(&dir);
    dir
}

pub fn exe_suffix() -> &'static str {
    if cfg!(windows) { ".exe" } else { "" }
}
