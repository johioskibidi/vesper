//! Vesper command line toolchain.

mod ast;
mod builtins;
mod calls;
mod codegen;
mod lexer;
mod loader;
mod migrate;
mod agent;
mod json;
mod native;
mod packaging;
mod parser;
mod types;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

pub const VERSION: &str = "0.1.0";

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let code = dispatch(&args);
    std::process::exit(code);
}

fn dispatch(args: &[String]) -> i32 {
    if args.is_empty() {
        print_help();
        return 0;
    }
    match args[0].as_str() {
        "help" | "-h" | "--help" => {
            if args.len() > 1 { print_command_help(&args[1]); } else { print_help(); }
            0
        }
        "version" | "-V" | "--version" => {
            println!("Vesper {} (zero-interpreter AOT toolchain)", VERSION);
            0
        }
        "run" => cmd_run(&args[1..]),
        "compile" | "build" => cmd_compile(&args[1..]),
        "bundle" => cmd_bundle(&args[1..]),
        "doctor" => cmd_doctor(),
        "engine" => cmd_engine(&args[1..]),
        "agent" | "ai" => cmd_agent(&args[1..]),
        "new" | "init" => cmd_new(&args[1..]),
        "fmt" | "format" => cmd_fmt(&args[1..]),
        other => {
            eprintln!("vesper: unknown command '{}'\n", other);
            print_help();
            2
        }
    }
}

fn print_help() {
    println!("Vesper {} — the zero-interpreter, ahead-of-time native programming language", VERSION);
    println!();
    println!("USAGE");
    println!("  vesper <command> [options]");
    println!();
    println!("COMMANDS");
    println!("  run <file> [--headless] [-- args...]   Compile ahead of time and run a .vsp, .vspep, or .rs (migration) app");
    println!("  compile <file>                         Compile to native builds: .apk, Windows .exe installer, macOS .dmg, Linux .tar.gz");
    println!("      --name <App Name>                  Set the app name (otherwise you are prompted)");
    println!("      --package <com.example.app>        Set the Android package name (otherwise you are prompted)");
    println!("      --out <folder>                     Output folder for all builds (default: dist/<app>)");
    println!("      --no-prompt                        Never prompt; use defaults for missing values");
    println!("      --release                          Optimize with -O3 (default)");
    println!("      --skip-mobile                      Skip Android APK packaging (desktop installers only)");
    println!("  engine [project.vspep] [options]       Launch Vesper Engine, written in Vesper (Studio + project tools)");
    println!("      --port <number>                    Local Studio port (default: 4317)");
    println!("      --no-open                          Do not open the Studio window in your browser");
    println!("      --dev                              Development mode");
    println!("      --build                            Build the current project (all installers) and exit");
    println!("  agent [prompt...] [options]            Vesper AI Agent: write, debug, and refactor Vesper code");
    println!("      --setup                            Configure Base URL, API Key (optional), Model, and protocol");
    println!("      --models, --fetch-models           Fetch available models from the configured endpoint");
    println!("      --base-url <url>                   OpenAI- or Anthropic-compatible API base URL");
    println!("      --api-key <key>                    API key (optional for local models)");
    println!("      --model <name>                     Model name");
    println!("      --protocol <openai|anthropic>      API protocol (auto-detected when omitted)");
    println!("      --reasoning <low|medium|high|deep> Reasoning effort level");
    println!("      --file <path>                      Attach a text/code file (repeatable)");
    println!("      --image <path>                     Attach an image (PNG/JPEG/GIF/WebP, repeatable)");
    println!("      --config                           Print current agent configuration");
    println!("      --chat                             Force interactive chat even when a prompt is given");
    println!("  new <name>                             Create a new Vesper/Engine project in ./<name>");
    println!("  fmt <file.vsp>                         Format a Vesper source file (basic, non-destructive whitespace cleanup)");
    println!("  doctor                                 Check Clang, Android SDK, and packaging tools");
    println!("  help [command]                         Show general help or help for one command");
    println!("  version                                Show the toolchain version");
    println!();
    println!("FILE TYPES");
    println!("  .vsp      Vesper source file");
    println!("  .vspep    Vesper Engine project file (references one or more .vsp scripts)");
    println!("  .rs       Accepted by run/compile in migration mode (common starter syntax is translated)");
    println!();
    println!("EXAMPLES");
    println!("  vesper run examples/01_hello_math/project.vspep");
    println!("  vesper run examples/02_roblox_gui/project.vspep");
    println!("  vesper compile examples/06_voxel_sandbox/project.vspep");
    println!("  vesper engine examples/06_voxel_sandbox/project.vspep --dev");
    println!("  vesper agent \"Explain async/await in Vesper\" --reasoning high");
}

fn print_command_help(cmd: &str) {
    match cmd {
        "run" => println!("vesper run <file> [--headless] [-- app args]\n\nCompiles the file ahead of time to a native executable with Clang, then runs it.\nThere is no interpreter. Use --headless to skip native UI/game event loops (for CI and tests)."),
        "compile" => println!("vesper compile <file> [--name NAME] [--package com.example.app] [--out DIR] [--no-prompt]\n\nPrompts for App Name and Android Package Name, then emits one folder with:\n  <App>.apk, <App>-setup.exe, <App>.dmg, <App>-linux.tar.gz"),
        "engine" => println!("vesper engine [project.vspep|folder] [--port N] [--no-open] [--dev] [--build]\n\nStarts Vesper Engine Studio (server written in Vesper). Default port: 4317.\nUses ./project.vspep if present; otherwise opens a writable copy of the bundled starter project.\n--build compiles the project entry to APK + Windows + macOS + Linux builds and exits."),
        "agent" => println!("vesper agent [prompt...] [--file path] [--image path] [--reasoning low|medium|high|deep]\n\nRuns the integrated Vesper AI Agent. Use --setup, --models, --config for configuration."),
        "new" => println!("vesper new <name>\n\nCreates <name>/ with <name>.vspep, src/main.vsp, and a README."),
        "doctor" => println!("vesper doctor\n\nChecks Clang, Java, Android SDK tools, DMG helper, and cross-compile options."),
        _ => print_help(),
    }
}

fn cmd_run(args: &[String]) -> i32 {
    if args.is_empty() {
        eprintln!("usage: vesper run <file.vsp|file.vspep|file.rs> [--headless] [-- args...]");
        return 2;
    }
    let mut migration = false;
    let mut headless = false;
    let mut file: Option<String> = None;
    let mut app_args: Vec<String> = vec![];
    let mut after_sep = false;
    for a in args {
        if after_sep { app_args.push(a.clone()); continue; }
        if a == "--" { after_sep = true; continue; }
        if a == "--headless" { headless = true; continue; }
        if a == "--migrate" { migration = true; continue; }
        if a == "--release" { continue; }
        if a.starts_with("--") && file.is_none() {
            eprintln!("vesper run: unknown option '{}'", a);
            return 2;
        }
        if file.is_none() { file = Some(a.clone()); } else { app_args.push(a.clone()); }
    }
    let file = match file {
        Some(f) => f,
        None => { eprintln!("vesper run: missing input file"); return 2; }
    };
    let entry = PathBuf::from(&file);
    if !entry.exists() {
        eprintln!("vesper run: file not found: {}", file);
        return 1;
    }
    let work = native::temp_work_dir("run");
    let exe = work.join(format!("app{}", native::exe_suffix()));
    let build_dir = work.join("src");
    eprint!("[vesper] compiling {} -> native ... ", file);
    use std::io::Write;
    let _ = std::io::stderr().flush();
    match native::compile_to_exe(&entry, migration, &exe, &build_dir, "2", None) {
        Ok(_) => eprintln!("ok"),
        Err(e) => {
            eprintln!("failed");
            eprintln!("{}", e);
            if std::env::var("VSP_KEEP_TEMP").is_err() { let _ = fs::remove_dir_all(&work); }
            return 1;
        }
    }
    let mut cmd = Command::new(&exe);
    if headless || std::env::var("VSP_HEADLESS").map(|v| !v.is_empty() && v != "0").unwrap_or(false) {
        cmd.env("VSP_HEADLESS", "1");
    }
    cmd.args(&app_args);
    let status = cmd.status();
    if std::env::var("VSP_KEEP_TEMP").is_err() {
        let _ = fs::remove_dir_all(&work);
    }
    match status {
        Ok(s) => s.code().unwrap_or(1),
        Err(e) => { eprintln!("vesper run: failed to start compiled app: {}", e); 1 }
    }
}

fn cmd_compile(args: &[String]) -> i32 {
    if args.is_empty() {
        eprintln!("usage: vesper compile <file.vsp|file.vspep|file.rs> [--name NAME] [--package com.example.app] [--out DIR] [--no-prompt] [--skip-mobile]");
        return 2;
    }
    let mut opts = packaging::CompileOptions::default();
    let mut input: Option<String> = None;
    let mut i = 0usize;
    while i < args.len() {
        let a = &args[i];
        match a.as_str() {
            "--name" | "-n" => { i += 1; if i >= args.len() { eprintln!("vesper compile: --name needs a value"); return 2; } opts.name = Some(args[i].clone()); }
            "--package" | "-p" => { i += 1; if i >= args.len() { eprintln!("vesper compile: --package needs a value"); return 2; } opts.package = Some(args[i].clone()); }
            "--out" | "-o" => { i += 1; if i >= args.len() { eprintln!("vesper compile: --out needs a value"); return 2; } opts.out_dir = Some(PathBuf::from(&args[i])); }
            "--no-prompt" | "-y" | "--yes" => opts.no_prompt = true,
            "--skip-mobile" | "--no-android" => opts.skip_mobile = true,
            "--release" => {}
            "--debug" => {}
            other if other.starts_with("--") && input.is_none() => { eprintln!("vesper compile: unknown option '{}'", other); return 2; }
            other => { if input.is_none() { input = Some(other.to_string()); } else { eprintln!("vesper compile: unexpected argument '{}'", other); return 2; } }
        }
        i += 1;
    }
    let input = match input { Some(s) => s, None => { eprintln!("vesper compile: missing input file"); return 2; } };
    let path = PathBuf::from(&input);
    if !path.exists() { eprintln!("vesper compile: file not found: {}", input); return 1; }
    match packaging::run_compile(&path, &opts) {
        Ok(b) => {
            println!();
            println!("Vesper build complete. All four builds are in one folder:");
            let folder = b.windows.parent().unwrap_or(Path::new("."));
            println!("  {}", folder.display());
            println!("    Android APK:         {}", b.apk.display());
            println!("    Windows installer:   {}", b.windows.display());
            println!("    macOS DMG installer: {}", b.dmg.display());
            println!("    Linux tar.gz:        {}", b.linux.display());
            0
        }
        Err(e) => { eprintln!("vesper compile failed: {}", e); 1 }
    }
}

/// Bundle a prebuilt staging folder into desktop installers (used to build the Vesper Engine installers).
fn cmd_bundle(args: &[String]) -> i32 {
    let mut stage: Option<PathBuf> = None;
    let mut name = "Vesper App".to_string();
    let mut exe = String::new();
    let mut out = PathBuf::from("installers");
    let mut addpath = false;
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--stage" => { i += 1; if i < args.len() { stage = Some(PathBuf::from(&args[i])); } }
            "--name" => { i += 1; if i < args.len() { name = args[i].clone(); } }
            "--exe" => { i += 1; if i < args.len() { exe = args[i].clone(); } }
            "--out" => { i += 1; if i < args.len() { out = PathBuf::from(&args[i]); } }
            "--addpath" => addpath = true,
            other => { eprintln!("vesper bundle: unknown option '{}'", other); return 2; }
        }
        i += 1;
    }
    let stage = match stage { Some(s) => s, None => { eprintln!("usage: vesper bundle --stage DIR --name NAME --exe app.exe --out DIR [--addpath]"); return 2; } };
    if !stage.is_dir() { eprintln!("vesper bundle: stage folder not found: {}", stage.display()); return 1; }
    let slug = packaging::slugify(&name);
    let _ = fs::create_dir_all(&out);
    // Collect files, excluding macOS .app bundles for the Windows payload.
    let mut win_files: Vec<(String, Vec<u8>)> = vec![];
    fn walk(base: &Path, rel: &Path, skip_app: bool, out: &mut Vec<(String, Vec<u8>)>) -> Result<(), String> {
        let dir = base.join(rel);
        for ent in fs::read_dir(&dir).map_err(|e| e.to_string())? {
            let ent = ent.map_err(|e| e.to_string())?;
            let child = rel.join(ent.file_name());
            let name = ent.file_name().to_string_lossy().to_string();
            if skip_app && name.ends_with(".app") && ent.path().is_dir() { continue; }
            if ent.path().is_dir() { walk(base, &child, skip_app, out)?; }
            else if ent.path().is_file() {
                out.push((child.to_string_lossy().replace('\\', "/"), fs::read(ent.path()).map_err(|e| e.to_string())?));
            }
        }
        Ok(())
    }
    if let Err(e) = walk(&stage, Path::new(""), true, &mut win_files) { eprintln!("vesper bundle: {}", e); return 1; }
    let manifest = format!("name={}\nexe={}\nshortcut={}\naddpath={}\nlaunch=1\n", name, exe, name, if addpath { 1 } else { 0 });
    let win_out = out.join(format!("{}-setup.exe", slug));
    if let Err(e) = packaging::build_installer_from_parts(&manifest, &win_files, &win_out) {
        eprintln!("vesper bundle: Windows installer failed: {}", e); return 1;
    }
    println!("  Windows installer: {}", win_out.display());
    let linux_out = out.join(format!("{}-linux-x86_64.tar.gz", slug));
    if let Err(e) = packaging::make_tar_gz(&stage, &linux_out) {
        eprintln!("vesper bundle: Linux archive failed: {}", e); return 1;
    }
    println!("  Linux tar.gz:      {}", linux_out.display());
    // DMG from the first .app directory in the stage (if present).
    let app_dir = fs::read_dir(&stage).ok().into_iter().flatten().filter_map(|e| e.ok()).map(|e| e.path()).find(|p| p.is_dir() && p.extension().and_then(|x| x.to_str()) == Some("app"));
    match (app_dir, packaging::find_dmg_tool()) {
        (Some(app_dir), Some(tool)) => {
            let dmg_out = fs::canonicalize(&out).unwrap_or(out.clone()).join(format!("{}.dmg", slug));
            match Command::new(&tool).arg("-name").arg(&name).arg("-out").arg(&dmg_out).arg("-source").arg(&app_dir).output() {
                Ok(o) if o.status.success() => println!("  macOS DMG:         {}", dmg_out.display()),
                Ok(o) => { eprintln!("vesper bundle: DMG failed: {}{}", String::from_utf8_lossy(&o.stdout), String::from_utf8_lossy(&o.stderr)); return 1; }
                Err(e) => { eprintln!("vesper bundle: cannot start DMG helper: {}", e); return 1; }
            }
        }
        (None, _) => eprintln!("vesper bundle: no .app bundle in stage; skipped DMG"),
        (_, None) => { eprintln!("vesper bundle: DMG helper not found; skipped DMG"); return 1; }
    }
    0
}
fn cmd_doctor() -> i32 {
    println!("Vesper doctor");
    println!("  vesper:    {}", VERSION);
    println!("  platform:  {}", std::env::consts::OS);
    match native::find_clang() {
        Some(c) => println!("  clang:     {}", c.display()),
        None => println!("  clang:     NOT FOUND (needed to compile)"),
    }
    match native::find_zig() {
        Some(z) => println!("  zig:       {} (cross-OS builds: Linux + macOS)", z.display()),
        None => println!("  zig:       not found (optional; Linux/macOS packaging falls back to install-time scripts)"),
    }
    match Command::new("java").arg("-version").output() {
        Ok(o) if o.status.success() => println!("  java:      available (Android APK packaging)"),
        _ => println!("  java:      NOT FOUND (needed for Android APK; --skip-mobile otherwise)"),
    }
    let sdk_hint = std::env::var("ANDROID_HOME").ok().or_else(|| std::env::var("ANDROID_SDK_ROOT").ok())
        .or_else(|| std::env::var("LOCALAPPDATA").ok().map(|l| format!("{}\\Android\\Sdk", l)));
    match sdk_hint {
        Some(p) if Path::new(&p).is_dir() => println!("  android:   {} (aapt2, d8, apksigner, zipalign, android.jar)", p),
        _ => println!("  android:   SDK not found (set ANDROID_HOME; use --skip-mobile to skip APK)"),
    }
    match packaging::find_dmg_tool() {
        Some(d) => println!("  dmg tool:  {}", d.display()),
        None => println!("  dmg tool:  not found (needed for .dmg packaging)"),
    }
    match Command::new("curl").arg("--version").output() {
        Ok(o) if o.status.success() => println!("  curl:      available (AI agent HTTP + HTTPS)"),
        _ => println!("  curl:      NOT FOUND (needed by the AI agent)"),
    }
    match find_engine_binary() {
        Some(e) => println!("  engine:    {}", e.display()),
        None => println!("  engine:    vesper-engine not found next to vesper (Studio / engine commands need it)"),
    }
    0
}
fn find_engine_binary() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("VSP_ENGINE_EXE") {
        if !p.trim().is_empty() && Path::new(&p).is_file() { return Some(PathBuf::from(p)); }
    }
    let exe_name = if cfg!(windows) { "vesper-engine.exe" } else { "vesper-engine" };
    let mut cands: Vec<PathBuf> = vec![];
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            cands.push(dir.join(exe_name));
            cands.push(dir.join("engine").join(exe_name));
            cands.push(dir.join("bin").join(exe_name));
            cands.push(dir.join("..").join("engine").join(exe_name));
            cands.push(dir.join("../../engine").join(exe_name));
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        cands.push(cwd.join("engine").join(exe_name));
        cands.push(cwd.join("engine/target").join(exe_name));
        cands.push(cwd.join("target").join("engine").join(exe_name));
    }
    cands.into_iter().find(|c| c.is_file())
}

fn find_studio_html() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("VSP_STUDIO") {
        if !p.trim().is_empty() && Path::new(&p).is_file() { return Some(PathBuf::from(p)); }
    }
    let mut cands: Vec<PathBuf> = vec![];
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            cands.push(dir.join("studio/index.html"));
            cands.push(dir.join("engine/studio/index.html"));
            cands.push(dir.join("../studio/index.html"));
            cands.push(dir.join("../../engine/studio/index.html"));
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        cands.push(cwd.join("engine/studio/index.html"));
        cands.push(cwd.join("studio/index.html"));
        cands.push(cwd.join("../studio/index.html"));
    }
    cands.into_iter().find(|c| c.is_file())
}

fn copy_dir_all(src: &Path, dst: &Path) -> std::io::Result<()> {
    fs::create_dir_all(dst)?;
    for ent in fs::read_dir(src)? {
        let ent = ent?;
        let from = ent.path();
        let to = dst.join(ent.file_name());
        if from.is_dir() { copy_dir_all(&from, &to)?; }
        else { fs::copy(&from, &to)?; }
    }
    Ok(())
}

fn find_bundled_starter() -> Option<PathBuf> {
    let mut cands: Vec<PathBuf> = vec![];
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            cands.push(dir.join("starter"));
            cands.push(dir.join("../starter"));
            cands.push(dir.join("engine/starter"));
            cands.push(dir.join("../../engine/starter"));
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        cands.push(cwd.join("starter"));
        cands.push(cwd.join("engine/starter"));
    }
    cands.into_iter().find(|c| c.join("project.vspep").is_file())
}

fn clean_abs_path(p: &Path) -> PathBuf {
    let c = fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let s = c.to_string_lossy().replace('\\', "/");
    let s = s.strip_prefix("//?/").unwrap_or(&s).to_string();
    PathBuf::from(s)
}

fn resolve_engine_project(explicit: Option<&str>) -> Result<PathBuf, String> {
    if let Some(p) = explicit {
        let pb = PathBuf::from(p);
        let file = if pb.is_dir() { pb.join("project.vspep") } else { pb };
        if !file.is_file() { return Err(format!("project file not found: {}", file.display())); }
        return Ok(clean_abs_path(&file));
    }
    let cwd = std::env::current_dir().map_err(|e| e.to_string())?;
    let local = cwd.join("project.vspep");
    if local.is_file() { return Ok(clean_abs_path(&local)); }
    if let Some(bundled) = find_bundled_starter() {
        let home = std::env::var_os("USERPROFILE").or_else(|| std::env::var_os("HOME")).map(PathBuf::from).unwrap_or_else(|| cwd.clone());
        let user_dir = home.join(".vesper").join("projects").join("starter");
        let user_proj = user_dir.join("project.vspep");
        if !user_proj.is_file() {
            if let Err(e) = copy_dir_all(&bundled, &user_dir) {
                eprintln!("vesper engine: warning: could not copy starter project to {}: {}", user_dir.display(), e);
            }
        }
        if user_proj.is_file() { return Ok(clean_abs_path(&user_proj)); }
        return Ok(clean_abs_path(&bundled.join("project.vspep")));
    }
    Err("no project found. Pass a .vspep file, or run inside a folder that has project.vspep.".to_string())
}

fn cmd_engine(args: &[String]) -> i32 {
    let mut project: Option<String> = None;
    let mut port: u32 = 4317;
    let mut no_open = false;
    let mut dev = false;
    let mut build_only = false;
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--port" | "-p" => {
                i += 1;
                if i >= args.len() { eprintln!("vesper engine: --port needs a number"); return 2; }
                match args[i].parse::<u32>() {
                    Ok(n) if (1..=65535).contains(&n) => port = n,
                    _ => { eprintln!("vesper engine: invalid port '{}'", args[i]); return 2; }
                }
            }
            "--no-open" => no_open = true,
            "--dev" => dev = true,
            "--build" => build_only = true,
            "--watch" => { dev = true; eprintln!("vesper engine: --watch is not a file watcher in v0.1; using --dev mode."); }
            "--help" | "-h" => { print_command_help("engine"); return 0; }
            other if other.starts_with("--") => { eprintln!("vesper engine: unknown option '{}'", other); return 2; }
            other => { if project.is_none() { project = Some(other.to_string()); } else { eprintln!("vesper engine: unexpected argument '{}'", other); return 2; } }
        }
        i += 1;
    }
    let project_path = match resolve_engine_project(project.as_deref()) {
        Ok(p) => p,
        Err(e) => { eprintln!("vesper engine: {}", e); return 1; }
    };
    if build_only {
        let meta = match loader::parse_vspep(&project_path) {
            Ok(m) => m,
            Err(e) => { eprintln!("vesper engine: {}", e); return 1; }
        };
        let opts = packaging::CompileOptions {
            name: Some(meta.name.clone()),
            package: Some(format!("com.vesper.{}", packaging::slugify(&meta.name).replace('-', ""))),
            out_dir: Some(meta.root.join("build")),
            no_prompt: true,
            skip_mobile: false,
        };
        println!("[vesper] building project '{}' ({}) ...", meta.name, project_path.display());
        return match packaging::run_compile(&meta.entry, &opts) {
            Ok(b) => {
                println!("Build complete:");
                println!("  {}", b.apk.display());
                println!("  {}", b.windows.display());
                println!("  {}", b.dmg.display());
                println!("  {}", b.linux.display());
                0
            }
            Err(e) => { eprintln!("vesper engine: build failed: {}", e); 1 }
        };
    }
    let engine_exe = match find_engine_binary() {
        Some(p) => p,
        None => {
            eprintln!("vesper engine: the Engine binary (vesper-engine) was not found.");
            eprintln!("  Build it from source, then place vesper-engine next to vesper (or set VSP_ENGINE_EXE).");
            return 1;
        }
    };
    let mut cmd = Command::new(&engine_exe);
    cmd.arg("--project").arg(&project_path).arg("--port").arg(port.to_string());
    if no_open { cmd.arg("--no-open"); }
    if dev { cmd.arg("--dev"); }
    if let Some(studio) = find_studio_html() {
        cmd.env("VSP_STUDIO", &studio);
    }
    if let Ok(exe) = std::env::current_exe() {
        cmd.env("VSP_VESPER_EXE", exe);
    }
    if dev { cmd.env("VSP_DEV", "1"); }
    match cmd.status() {
        Ok(st) => st.code().unwrap_or(0),
        Err(e) => { eprintln!("vesper engine: cannot start {}: {}", engine_exe.display(), e); 1 }
    }
}
fn cmd_agent(args: &[String]) -> i32 {
    agent::run(args)
}
fn cmd_new(args: &[String]) -> i32 {
    let name = match args.first() { Some(n) => n.clone(), None => { eprintln!("usage: vesper new <name>"); return 2; } };
    let dir = PathBuf::from(&name);
    if dir.exists() { eprintln!("vesper new: '{}' already exists", name); return 1; }
    let _ = fs::create_dir_all(dir.join("src"));
    let project = format!("[project]\nname = \"{}\"\nentry = \"src/main.vsp\"\nversion = \"0.1.0\"\n\n[window]\nwidth = 1280\nheight = 720\n", name);
    let _ = fs::write(dir.join(format!("{}.vspep", name)), project);
    let _ = fs::write(dir.join("src/main.vsp"), "\"Hello from Vesper!\"\n1 + 2 * 5 - 1\n");
    let _ = fs::write(dir.join("README.md"), format!("# {}\n\nCreated with `vesper new`.\n\n```sh\nvesper run {}.vspep\nvesper compile {}.vspep\n```\n", name, name, name));
    println!("Created {} at {}", name, dir.display());
    0
}
fn cmd_fmt(args: &[String]) -> i32 {
    let path = match args.first() { Some(p) => Path::new(p), None => { eprintln!("usage: vesper fmt <file.vsp>"); return 2; } };
    match fs::read_to_string(path) {
        Ok(src) => {
            let mut out = String::new();
            for line in src.lines() {
                let trimmed = line.trim_end();
                out.push_str(trimmed);
                out.push('\n');
            }
            let _ = fs::write(path, out);
            println!("formatted {}", path.display());
            0
        }
        Err(e) => { eprintln!("vesper fmt: {}", e); 1 }
    }
}
