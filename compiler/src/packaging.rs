//! Packaging pipeline: turns a compiled Vesper app into Android APK, Windows EXE installer,
//! macOS DMG, and Linux tar.gz installers in one output folder.

use std::fs;
use std::io::{self, IsTerminal, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::loader;
use crate::native;

pub const STUB: &[u8] = include_bytes!("../assets/vesper-installer-stub.exe");

#[derive(Debug, Clone, Default)]
pub struct CompileOptions {
    pub name: Option<String>,
    pub package: Option<String>,
    pub out_dir: Option<PathBuf>,
    pub no_prompt: bool,
    pub skip_mobile: bool,
}

#[derive(Debug, Clone)]
pub struct BuiltArtifacts {
    pub apk: PathBuf,
    pub windows: PathBuf,
    pub dmg: PathBuf,
    pub linux: PathBuf,
}

pub fn slugify(name: &str) -> String {
    let mut out = String::new();
    let mut last_dash = false;
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() {
            out.push(ch.to_ascii_lowercase());
            last_dash = false;
        } else if !last_dash && !out.is_empty() {
            out.push('-');
            last_dash = true;
        }
    }
    while out.ends_with('-') {
        out.pop();
    }
    if out.is_empty() { "vesper-app".to_string() } else { out }
}

fn default_package(name: &str) -> String {
    let mut s: String = name.chars().filter(|c| c.is_ascii_alphanumeric()).map(|c| c.to_ascii_lowercase()).collect();
    if s.is_empty() || s.chars().next().map(|c| c.is_ascii_digit()).unwrap_or(true) {
        s = format!("app{}", s);
    }
    format!("com.vesper.{}", s)
}

fn valid_package(pkg: &str) -> bool {
    if pkg.is_empty() || pkg.len() > 120 {
        return false;
    }
    let parts: Vec<&str> = pkg.split('.').collect();
    if parts.len() < 2 {
        return false;
    }
    for p in parts {
        if p.is_empty() || p.len() > 50 {
            return false;
        }
        let mut chars = p.chars();
        match chars.next() {
            Some(c) if c.is_ascii_alphabetic() => {}
            _ => return false,
        }
        if !chars.all(|c| c.is_ascii_alphanumeric() || c == '_') {
            return false;
        }
        // Java keywords are not valid package segments.
        let kw = ["abstract","assert","boolean","break","byte","case","catch","char","class","const","continue","default","do","double","else","enum","extends","final","finally","float","for","goto","if","implements","import","instanceof","int","interface","long","native","new","package","private","protected","public","return","short","static","strictfp","super","switch","synchronized","this","throw","throws","transient","try","void","volatile","while"];
        if kw.contains(&p) {
            return false;
        }
    }
    true
}

fn prompt_line(prompt: &str, default: &str) -> String {
    print!("{} [{}]: ", prompt, default);
    let _ = io::stdout().flush();
    let mut line = String::new();
    match io::stdin().read_line(&mut line) {
        Ok(0) | Err(_) => default.to_string(),
        Ok(_) => {
            let t = line.trim();
            if t.is_empty() { default.to_string() } else { t.to_string() }
        }
    }
}

pub fn run_compile(input: &Path, opts: &CompileOptions) -> Result<BuiltArtifacts, String> {
    let (entry, meta, migration) = loader::resolve_entry(input)?;
    if !entry.exists() {
        return Err(format!("entry file not found: {}", entry.display()));
    }
    let default_name = meta.as_ref().map(|m| m.name.clone()).unwrap_or_else(|| {
        input.file_stem().and_then(|s| s.to_str()).unwrap_or("Vesper App").replace('_', " ")
    });
    let default_name = if default_name.trim().is_empty() { "Vesper App".to_string() } else { default_name };
    let default_pkg = default_package(&default_name);
    let mut app_name = opts.name.clone().unwrap_or_default();
    let mut package = opts.package.clone().unwrap_or_default();
    if !opts.no_prompt {
        eprintln!("Vesper compile — enter app details (press Enter to accept the default)");
        if app_name.is_empty() {
            app_name = prompt_line("App Name", &default_name);
        }
        if package.is_empty() {
            loop {
                let p = prompt_line("Android Package Name", &default_pkg);
                if valid_package(&p) {
                    package = p;
                    break;
                }
                if io::stdin().is_terminal() {
                    eprintln!("  '{}' is not a valid Android package name. Use a form like com.test.example.", p);
                    continue;
                }
                package = default_pkg.clone();
                break;
            }
        }
    } else {
        if app_name.is_empty() { app_name = default_name.clone(); }
        if package.is_empty() { package = default_pkg.clone(); }
    }
    if app_name.trim().is_empty() { app_name = default_name.clone(); }
    if package.trim().is_empty() { package = default_pkg.clone(); }
    if !valid_package(&package) {
        return Err(format!("invalid Android package name '{}'. Example: com.test.example", package));
    }
    let slug = slugify(&app_name);
    let out_dir = opts.out_dir.clone().unwrap_or_else(|| PathBuf::from("dist").join(&slug));
    fs::create_dir_all(&out_dir).map_err(|e| format!("cannot create output folder {}: {}", out_dir.display(), e))?;
    let work = native::temp_work_dir("compile");
    let src_dir = work.join("c");
    eprintln!("[vesper] compiling {} (AOT, optimized) ...", entry.display());
    let (app_c_source, loaded) = native::generate_c_for(&entry, migration)?;
    native::write_runtime(&src_dir)?;
    let app_c = src_dir.join("app.c");
    fs::write(&app_c, &app_c_source).map_err(|e| e.to_string())?;
    let c_files = vec![app_c.clone(), src_dir.join("vesper_runtime.c"), src_dir.join("vesper_http.c"), src_dir.join("vesper_ui.c")];
    let version = meta.as_ref().map(|m| m.version.clone()).unwrap_or_else(|| "0.1.0".to_string());
    let source_text = fs::read_to_string(loaded.files.last().unwrap_or(&entry)).unwrap_or_default();

    // 1) Host native binary (Windows .exe on this machine) + self-extracting installer.
    eprintln!("[vesper] building Windows installer ...");
    let host_exe = work.join(format!("{}_app.exe", slug));
    native::compile_c_files(&c_files, None, &host_exe, None, &src_dir, "3")?;
    let app_exe_bytes = fs::read(&host_exe).map_err(|e| format!("cannot read built app: {}", e))?;
    let win_out = out_dir.join(format!("{}-setup.exe", slug));
    let manifest = format!("name={}\nexe={}.exe\nshortcut={}\naddpath=0\nlaunch=1\n", app_name.replace('\n', " "), slug, app_name.replace('\n', " "));
    build_installer_from_parts(&manifest, &[(format!("{}.exe", slug), app_exe_bytes)], &win_out)?;
    fs::copy(&host_exe, work.join(format!("{}.exe", slug))).ok();

    // 2) Android APK.
    let mut apk_out = out_dir.join(format!("{}.apk", slug));
    if opts.skip_mobile {
        apk_out = out_dir.join(format!("{}.apk.skipped", slug));
        let _ = fs::write(&apk_out, "Android packaging was skipped with --skip-mobile.\n");
        eprintln!("[vesper] skipping Android APK (--skip-mobile)");
    } else {
        eprintln!("[vesper] building Android APK ({}) ...", package);
        if let Err(e) = build_apk(&app_name, &package, &version, &source_text, &apk_out, &work.join("android")) {
            return Err(format!("Android APK packaging failed: {}\nTip: install Android SDK build-tools + platform and a JDK, or pass --skip-mobile.", e));
        }
    }

    // 3) Linux tar.gz installer.
    eprintln!("[vesper] building Linux installer ...");
    let linux_stage = work.join("linux-stage");
    fs::create_dir_all(&linux_stage).map_err(|e| e.to_string())?;
    let linux_bin = work.join(format!("{}_linux", slug));
    let linux_target = if cfg!(target_os = "windows") || !cfg!(target_os = "linux") { Some("x86_64-linux-musl") } else { None };
    let mut linux_native_ok = true;
    if let Some(target) = linux_target {
        if let Err(e) = native::compile_c_with_zig(&c_files, &linux_bin, target, &src_dir, "2") {
            // Fallback 1: WSL gcc.
            match wsl_build_linux(&src_dir, &slug, &work) {
                Ok(()) => { let _ = fs::copy(work.join(format!("{}_wsl", slug)), &linux_bin); }
                Err(e2) => {
                    linux_native_ok = false;
                    eprintln!("[vesper] warning: could not cross-compile a Linux executable ({}; {}). Packaging C source with an install-time build script instead.", first_line(&e), first_line(&e2));
                }
            }
        }
    } else {
        fs::copy(std::env::current_exe().unwrap_or_default(), &linux_bin).ok();
    }
    let install_sh = format!(
        "#!/bin/sh\n# {name} installer for Linux\nset -e\nAPP=\"{slug}\"\nDEST=\"${{XDG_DATA_HOME:-$HOME/.local/share}}/vesper/apps/$APP\"\nBIN=\"${{HOME}}/.local/bin\"\nmkdir -p \"$DEST\" \"$BIN\"\ncp -f \"$(dirname \"$0\")/payload/$APP\" \"$DEST/$APP\"\nchmod +x \"$DEST/$APP\"\nln -sf \"$DEST/$APP\" \"$BIN/$APP\"\nif [ -d \"$(dirname \"$0\")/payload/source\" ]; then cp -R \"$(dirname \"$0\")/payload/source\" \"$DEST/source\"; fi\necho \"Installed {name}. Run: $APP\"\n",
        name = app_name.replace('"', "'"), slug = slug
    );
    let payload_dir = linux_stage.join("payload");
    fs::create_dir_all(&payload_dir).map_err(|e| e.to_string())?;
    fs::write(linux_stage.join("install.sh"), install_sh).map_err(|e| e.to_string())?;
    if linux_native_ok && linux_bin.exists() {
        fs::copy(&linux_bin, payload_dir.join(&slug)).map_err(|e| e.to_string())?;
        if !cfg!(unix) {
            // Mark executable in the tar headers; GNU tar on Windows lacks a reliable chmod.
            let _ = Command::new("chmod").arg("+x").arg(payload_dir.join(&slug)).status();
        }
        fs::write(linux_stage.join("README.txt"), format!("{name} v{version} — Linux x86_64 installer\n\nExtract this archive and run:\n  sh install.sh\n\nThis launches the standalone native executable installed to ~/.local/bin/{slug}.\n", name = app_name, version = version, slug = slug)).ok();
    } else {
        // Source fallback: install script builds with gcc locally.
        let src_payload = payload_dir.join("source");
        fs::create_dir_all(&src_payload).map_err(|e| e.to_string())?;
        for f in ["app.c", "vesper_runtime.h", "vesper_runtime.c", "vesper_http.c", "vesper_ui.c"] {
            fs::copy(src_dir.join(f), src_payload.join(f)).map_err(|e| e.to_string())?;
        }
        let sh = format!("#!/bin/sh\n# {name} installer for Linux (builds from generated C; needs gcc)\nset -e\nHERE=\"$(cd \"$(dirname \"$0\")\" && pwd)\"\nAPP=\"{slug}\"\nDEST=\"${{XDG_DATA_HOME:-$HOME/.local/share}}/vesper/apps/$APP\"\nBIN=\"${{HOME}}/.local/bin\"\nmkdir -p \"$DEST\" \"$BIN\"\ngcc -O2 -std=gnu11 -w -I \"$HERE/payload/source\" \"$HERE/payload/source/app.c\" \"$HERE/payload/source/vesper_runtime.c\" \"$HERE/payload/source/vesper_http.c\" \"$HERE/payload/source/vesper_ui.c\" -o \"$DEST/$APP\" -lm -lpthread\nchmod +x \"$DEST/$APP\"\nln -sf \"$DEST/$APP\" \"$BIN/$APP\"\necho \"Installed {name}. Run: $APP\"\n", name = app_name.replace('"', "'"), slug = slug);
        fs::write(linux_stage.join("install.sh"), sh).map_err(|e| e.to_string())?;
    }
    let linux_out = out_dir.join(format!("{}-linux-x86_64.tar.gz", slug));
    make_tar_gz(&linux_stage, &linux_out)?;

    // 4) macOS DMG.
    eprintln!("[vesper] building macOS DMG ...");
    let app_dir = work.join("mac").join(format!("{}.app", app_display_bundle_name(&app_name)));
    build_mac_bundle(&app_dir, &app_name, &package, &version, &c_files, &src_dir, &work)?;
    let dmg_out = out_dir.join(format!("{}.dmg", slug));
    let dmg_tool = find_dmg_tool().ok_or_else(|| "DMG helper 'vsp-dmg' was not found. Set VSP_DMG_TOOL or run from the Vesper repository (tools/bin/vsp-dmg.exe).".to_string())?;
    let out_abs = fs::canonicalize(&out_dir).unwrap_or(out_dir.clone()).join(format!("{}.dmg", slug));
    let output = Command::new(&dmg_tool)
        .arg("-name").arg(&app_name)
        .arg("-out").arg(&out_abs)
        .arg("-source").arg(&app_dir)
        .output()
        .map_err(|e| format!("failed to start DMG helper {}: {}", dmg_tool.display(), e))?;
    if !output.status.success() || !out_abs.exists() {
        return Err(format!("DMG packaging failed:\n{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr)));
    }
    if out_abs != dmg_out { let _ = out_abs; }

    let built = BuiltArtifacts { apk: apk_out, windows: win_out, dmg: dmg_out, linux: linux_out };
    let manifest_path = out_dir.join("BUILD-INFO.txt");
    let _ = fs::write(&manifest_path, format!(
        "Vesper build information\n========================\nApp Name: {}\nAndroid Package: {}\nEntry: {}\nVersion: {}\n\nArtifacts:\n  {}\n  {}\n  {}\n  {}\n\nNotes:\n- Desktop runtime output is native AOT machine code (Clang backend).\n- The Android build is a signed preview shell with the app details bundled in assets/www/index.html.\n- macOS/Linux desktop UI uses the console fallback in runtime v0.1; Vesper Engine (Kotlin desktop Studio) is a separate desktop app and uses no HTTP server.\n",
        app_name, package, entry.display(), version,
        built.apk.file_name().unwrap_or_default().to_string_lossy(),
        built.windows.file_name().unwrap_or_default().to_string_lossy(),
        built.dmg.file_name().unwrap_or_default().to_string_lossy(),
        built.linux.file_name().unwrap_or_default().to_string_lossy(),
    ));
    if std::env::var("VSP_KEEP_TEMP").is_err() { let _ = fs::remove_dir_all(&work); }
    Ok(built)
}

fn app_display_bundle_name(name: &str) -> String {
    let cleaned: String = name.chars().filter(|c| c.is_ascii_alphanumeric() || *c == ' ' || *c == '-' || *c == '_').collect();
    let trimmed = cleaned.trim();
    if trimmed.is_empty() { "Vesper".to_string() } else { trimmed.to_string() }
}

fn first_line(s: &str) -> String {
    s.lines().find(|l| !l.trim().is_empty()).unwrap_or("").chars().take(180).collect()
}

pub fn build_installer_from_parts(manifest: &str, files: &[(String, Vec<u8>)], out: &Path) -> Result<(), String> {
    let mut payload: Vec<u8> = Vec::new();
    let push_entry = |buf: &mut Vec<u8>, path: &str, data: &[u8]| {
        buf.extend_from_slice(&(path.len() as u32).to_le_bytes());
        buf.extend_from_slice(path.as_bytes());
        buf.extend_from_slice(&(data.len() as u32).to_le_bytes());
        buf.extend_from_slice(data);
    };
    push_entry(&mut payload, "install.txt", manifest.as_bytes());
    for (p, d) in files {
        push_entry(&mut payload, &p.replace('\\', "/"), d);
    }
    if let Some(parent) = out.parent() { fs::create_dir_all(parent).map_err(|e| e.to_string())?; }
    let mut f = fs::File::create(out).map_err(|e| format!("cannot create {}: {}", out.display(), e))?;
    f.write_all(STUB).map_err(|e| e.to_string())?;
    f.write_all(&payload).map_err(|e| e.to_string())?;
    f.write_all(&(payload.len() as u64).to_le_bytes()).map_err(|e| e.to_string())?;
    f.write_all(b"VSPK1\0\0\0").map_err(|e| e.to_string())?;
    Ok(())
}

pub fn collect_dir_files(base: &Path, rel: &Path, out: &mut Vec<(String, Vec<u8>)>) -> Result<(), String> {
    let dir = base.join(rel);
    let rd = fs::read_dir(&dir).map_err(|e| format!("cannot list {}: {}", dir.display(), e))?;
    for ent in rd {
        let ent = ent.map_err(|e| e.to_string())?;
        let name = ent.file_name();
        let child = rel.join(&name);
        let meta = ent.metadata().map_err(|e| e.to_string())?;
        if meta.is_dir() {
            collect_dir_files(base, &child, out)?;
        } else if meta.is_file() {
            let rel_str = child.to_string_lossy().replace('\\', "/");
            let data = fs::read(ent.path()).map_err(|e| format!("cannot read {}: {}", ent.path().display(), e))?;
            out.push((rel_str, data));
        }
    }
    Ok(())
}

pub fn make_tar_gz(stage: &Path, out: &Path) -> Result<(), String> {
    if let Some(parent) = out.parent() { fs::create_dir_all(parent).map_err(|e| e.to_string())?; }
    if out.exists() { let _ = fs::remove_file(out); }
    let status = Command::new("tar")
        .arg("-czf").arg(out)
        .arg("-C").arg(stage)
        .arg(".")
        .status()
        .map_err(|e| format!("cannot start tar: {}", e))?;
    if !status.success() || !out.exists() {
        return Err(format!("tar failed to create {}", out.display()));
    }
    Ok(())
}

fn to_wsl_path(p: &Path) -> String {
    let abs = fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let raw = abs.to_string_lossy().replace('\\', "/");
    let s = raw.strip_prefix("//?/").map(|x| x.to_string()).unwrap_or(raw);
    let b = s.as_bytes();
    if b.len() >= 2 && b[1] == b':' {
        let drive = (b[0] as char).to_ascii_lowercase();
        format!("/mnt/{}{}", drive, &s[2..])
    } else {
        s
    }
}

fn wsl_build_linux(src_dir: &Path, slug: &str, work: &Path) -> Result<(), String> {
    let wsl_src = to_wsl_path(src_dir);
    let wsl_out = to_wsl_path(&work.join(format!("{}_wsl", slug)));
    let script = format!("cd '{}' && gcc -O2 -std=gnu11 -w -I . app.c vesper_runtime.c vesper_http.c vesper_ui.c -o '{}' -lm -lpthread", wsl_src, wsl_out);
    let output = Command::new("wsl").args(["-d", "Ubuntu", "--", "bash", "-lc", &script]).output().map_err(|e| format!("wsl unavailable: {}", e))?;
    if !output.status.success() || !work.join(format!("{}_wsl", slug)).exists() {
        return Err(format!("wsl gcc failed: {}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr)));
    }
    Ok(())
}

pub fn find_dmg_tool() -> Option<PathBuf> {
    if let Ok(p) = std::env::var("VSP_DMG_TOOL") {
        if Path::new(&p).is_file() {
            return Some(PathBuf::from(p));
        }
    }
    let mut cands = vec![];
    if let Ok(exe) = std::env::current_exe() {
        if let Some(d) = exe.parent() {
            for rel in ["tools/vsp-dmg.exe", "vsp-dmg.exe", "vsp-dmg", "tools/bin/vsp-dmg.exe", "../../tools/bin/vsp-dmg.exe", "../../../tools/bin/vsp-dmg.exe", "../../../../tools/bin/vsp-dmg.exe", "../../../../../tools/bin/vsp-dmg.exe"] {
                cands.push(d.join(rel));
            }
        }
    }
    if let Ok(cwd) = std::env::current_dir() {
        for rel in ["tools/bin/vsp-dmg.exe", "../tools/bin/vsp-dmg.exe", "tools/vsp-dmg.exe"] {
            cands.push(cwd.join(rel));
        }
    }
    cands.into_iter().find(|p| p.is_file())
}

pub fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

// ---------- Android APK pipeline ----------

struct AndroidSdk {
    aapt2: PathBuf,
    zipalign: PathBuf,
    d8_jar: PathBuf,
    apksigner_jar: PathBuf,
    android_jar: PathBuf,
}

fn find_android_sdk() -> Option<AndroidSdk> {
    let mut roots: Vec<PathBuf> = vec![];
    for var in ["ANDROID_HOME", "ANDROID_SDK_ROOT"] {
        if let Ok(v) = std::env::var(var) {
            if !v.trim().is_empty() { roots.push(PathBuf::from(v)); }
        }
    }
    if let Ok(local) = std::env::var("LOCALAPPDATA") {
        roots.push(PathBuf::from(local).join("Android").join("Sdk"));
    }
    if let Ok(home) = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")) {
        roots.push(PathBuf::from(&home).join("Android").join("Sdk"));
        roots.push(PathBuf::from(&home).join("Library").join("Android").join("sdk"));
    }
    for root in roots {
        let bt_root = root.join("build-tools");
        let mut versions: Vec<PathBuf> = match fs::read_dir(&bt_root) {
            Ok(rd) => rd.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.is_dir()).collect(),
            Err(_) => continue,
        };
        versions.sort();
        versions.reverse();
        let mut chosen: Option<AndroidSdk> = None;
        for bt in versions {
            let aapt2 = bt.join(if cfg!(windows) { "aapt2.exe" } else { "aapt2" });
            let zipalign = bt.join(if cfg!(windows) { "zipalign.exe" } else { "zipalign" });
            let d8 = bt.join("lib").join("d8.jar");
            let signer = bt.join("lib").join("apksigner.jar");
            if aapt2.is_file() && zipalign.is_file() && d8.is_file() && signer.is_file() {
                let plats = root.join("platforms");
                let mut jars: Vec<PathBuf> = fs::read_dir(&plats).ok().into_iter().flatten().filter_map(|e| e.ok().map(|e| e.path().join("android.jar"))).filter(|p| p.is_file()).collect();
                jars.sort();
                jars.reverse();
                // Prefer a stable API level when available (35/36), otherwise newest.
                let preferred = jars.iter().find(|p| p.to_string_lossy().contains("android-35") || p.to_string_lossy().contains("android-36")).cloned().or_else(|| jars.first().cloned());
                if let Some(android_jar) = preferred {
                    chosen = Some(AndroidSdk { aapt2, zipalign, d8_jar: d8, apksigner_jar: signer, android_jar });
                    break;
                }
            }
        }
        if chosen.is_some() {
            return chosen;
        }
    }
    None
}

fn run_cmd(cmd: &mut Command, label: &str) -> Result<String, String> {
    let output = cmd.output().map_err(|e| format!("{}: failed to start: {}", label, e))?;
    if !output.status.success() {
        return Err(format!("{} failed (exit {:?}):\n{}{}", label, output.status.code(), String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr)));
    }
    Ok(format!("{}{}", String::from_utf8_lossy(&output.stdout), String::from_utf8_lossy(&output.stderr)))
}

fn xml_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;").replace('\'', "&apos;")
}

pub fn build_apk(app_name: &str, package: &str, version: &str, source: &str, out_apk: &Path, work: &Path) -> Result<(), String> {
    let sdk = find_android_sdk().ok_or_else(|| "Android SDK not found (need build-tools with aapt2, d8.jar, apksigner.jar, zipalign and a platform android.jar). Set ANDROID_HOME.".to_string())?;
    if !sdk.d8_jar.exists() || !sdk.apksigner_jar.exists() {
        return Err("Android SDK build-tools jars are missing".into());
    }
    let _ = fs::remove_dir_all(work);
    let res_values = work.join("res").join("values");
    let src_pkg_dir = work.join("src").join("com").join("vesper").join("mobile");
    let assets_www = work.join("assets").join("www");
    let add_dir = work.join("add");
    for d in [&res_values, &src_pkg_dir, &assets_www, &add_dir, &work.join("classes"), &work.join("dex"), &work.join("gen")] {
        fs::create_dir_all(d).map_err(|e| format!("mkdir {}: {}", d.display(), e))?;
    }
    let strings = format!("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<resources><string name=\"app_name\">{}</string></resources>\n", xml_escape(app_name));
    fs::write(res_values.join("strings.xml"), strings).map_err(|e| e.to_string())?;
    let manifest = format!(
        "<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<manifest xmlns:android=\"http://schemas.android.com/apk/res/android\" package=\"{pkg}\" android:versionCode=\"1\" android:versionName=\"{ver}\">\n  <uses-sdk android:minSdkVersion=\"24\" android:targetSdkVersion=\"35\" />\n  <uses-permission android:name=\"android.permission.INTERNET\" />\n  <application android:label=\"@string/app_name\" android:allowBackup=\"true\" android:usesCleartextTraffic=\"true\" android:theme=\"@android:style/Theme.Material.NoActionBar\">\n    <activity android:name=\"com.vesper.mobile.MainActivity\" android:exported=\"true\" android:configChanges=\"orientation|screenSize|keyboardHidden\">\n      <intent-filter>\n        <action android:name=\"android.intent.action.MAIN\" />\n        <category android:name=\"android.intent.category.LAUNCHER\" />\n      </intent-filter>\n    </activity>\n  </application>\n</manifest>\n",
        pkg = package, ver = xml_escape(version)
    );
    fs::write(work.join("AndroidManifest.xml"), manifest).map_err(|e| e.to_string())?;
    let java = r#"package com.vesper.mobile;

import android.app.Activity;
import android.os.Bundle;
import android.view.View;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;

public class MainActivity extends Activity {
    private WebView web;
    @Override
    protected void onCreate(Bundle savedInstanceState) {
        super.onCreate(savedInstanceState);
        web = new WebView(this);
        WebSettings s = web.getSettings();
        s.setJavaScriptEnabled(true);
        s.setDomStorageEnabled(true);
        web.setBackgroundColor(0xFF0B1220);
        web.setWebViewClient(new WebViewClient());
        setContentView(web);
        web.loadUrl("file:///android_asset/www/index.html");
    }
    @Override
    public void onBackPressed() {
        if (web != null && web.canGoBack()) web.goBack();
        else super.onBackPressed();
    }
}
"#;
    fs::write(src_pkg_dir.join("MainActivity.java"), java).map_err(|e| e.to_string())?;
    fs::write(assets_www.join("index.html"), mobile_html(app_name, package, version, source)).map_err(|e| e.to_string())?;

    // aapt2 compile + link
    let compiled = work.join("compiled.zip");
    let out = run_cmd(Command::new(&sdk.aapt2).arg("compile").arg("--dir").arg(work.join("res")).arg("-o").arg(&compiled), "aapt2 compile");
    if let Err(e) = out {
        // --dir with a single values file works only if res contains a values dir; surface the error.
        return Err(e);
    }
    let base_apk = work.join("base.apk");
    run_cmd(
        Command::new(&sdk.aapt2)
            .arg("link").arg("-o").arg(&base_apk)
            .arg("-I").arg(&sdk.android_jar)
            .arg("--manifest").arg(work.join("AndroidManifest.xml"))
            .arg("-R").arg(&compiled)
            .arg("--java").arg(work.join("gen"))
            .arg("--min-sdk-version").arg("24")
            .arg("--target-sdk-version").arg("35")
            .arg("--version-code").arg("1")
            .arg("--version-name").arg(version)
            .arg("--auto-add-overlay"),
        "aapt2 link",
    )?;
    run_cmd(
        Command::new("javac")
            .arg("-source").arg("8").arg("-target").arg("8").arg("-Xlint:-options")
            .arg("-encoding").arg("UTF-8")
            .arg("-classpath").arg(&sdk.android_jar)
            .arg("-d").arg(work.join("classes"))
            .arg(src_pkg_dir.join("MainActivity.java")),
        "javac",
    )?;
    run_cmd(
        Command::new("java")
            .arg("-cp").arg(&sdk.d8_jar).arg("com.android.tools.r8.D8")
            .arg("--release").arg("--lib").arg(&sdk.android_jar).arg("--min-api").arg("24")
            .arg("--output").arg(work.join("dex"))
            .arg(work.join("classes").join("com").join("vesper").join("mobile").join("MainActivity.class")),
        "d8",
    )?;
    let dex_file = work.join("dex").join("classes.dex");
    if !dex_file.exists() {
        return Err("d8 did not produce classes.dex".into());
    }
    fs::copy(&base_apk, add_dir.join("unsigned.apk")).map_err(|e| e.to_string())?;
    fs::copy(&dex_file, add_dir.join("classes.dex")).map_err(|e| e.to_string())?;
    fs::create_dir_all(add_dir.join("assets").join("www")).map_err(|e| e.to_string())?;
    fs::copy(assets_www.join("index.html"), add_dir.join("assets").join("www").join("index.html")).map_err(|e| e.to_string())?;
    run_cmd(Command::new("jar").arg("--update").arg("--file").arg("unsigned.apk").arg("classes.dex").arg("assets/www/index.html").current_dir(&add_dir), "jar update")?;
    let aligned = work.join("aligned.apk");
    run_cmd(Command::new(&sdk.zipalign).arg("-f").arg("-p").arg("4").arg(add_dir.join("unsigned.apk")).arg(&aligned), "zipalign")?;
    // Debug keystore.
    let home = std::env::var("HOME").or_else(|_| std::env::var("USERPROFILE")).unwrap_or_else(|_| ".".into());
    let ks_dir = PathBuf::from(home).join(".vesper");
    fs::create_dir_all(&ks_dir).ok();
    let keystore = ks_dir.join("android-debug.keystore");
    if !keystore.exists() {
        run_cmd(
            Command::new("keytool").args(["-genkeypair", "-v", "-keystore"]).arg(&keystore)
                .args(["-storepass", "android", "-keypass", "android", "-alias", "androiddebugkey", "-keyalg", "RSA", "-keysize", "2048", "-validity", "10000", "-dname", "CN=Vesper Debug,O=Vesper,C=US", "-noprompt"]),
            "keytool",
        )?;
    }
    if let Some(parent) = out_apk.parent() { fs::create_dir_all(parent).map_err(|e| e.to_string())?; }
    if out_apk.exists() { let _ = fs::remove_file(out_apk); }
    run_cmd(
        Command::new("java").arg("-jar").arg(&sdk.apksigner_jar).arg("sign")
            .arg("--ks").arg(&keystore).arg("--ks-pass").arg("pass:android").arg("--key-pass").arg("pass:android")
            .arg("--min-sdk-version").arg("24").arg("--v1-signing-enabled").arg("true").arg("--v2-signing-enabled").arg("true")
            .arg("--out").arg(out_apk).arg(&aligned),
        "apksigner sign",
    )?;
    run_cmd(Command::new("java").arg("-jar").arg(&sdk.apksigner_jar).arg("verify").arg(out_apk), "apksigner verify")?;
    let _ = fs::remove_file(PathBuf::from(format!("{}.idsig", out_apk.display())));
    Ok(())
}

fn mobile_html(app_name: &str, package: &str, version: &str, source: &str) -> String {
    let name = html_escape(app_name);
    let pkg = html_escape(package);
    let src = html_escape(source);
    format!(r#"<!doctype html>
<html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>{name}</title>
<style>
:root{{color-scheme:dark}}*{{box-sizing:border-box}}body{{margin:0;font-family:system-ui,Segoe UI,Roboto,sans-serif;background:#0b1220;color:#e2e8f0}}
header{{padding:28px 22px 22px;background:linear-gradient(145deg,#0f2b26,#0b1220 60%);border-bottom:1px solid #1e293b}}
.badge{{display:inline-block;font-size:11px;letter-spacing:.12em;text-transform:uppercase;color:#34d399;border:1px solid #065f46;border-radius:999px;padding:5px 10px;margin-bottom:14px}}
h1{{margin:0 0 6px;font-size:28px;color:#f8fafc}}p.sub{{margin:0;color:#94a3b8;font-size:13px;word-break:break-all}}
main{{padding:18px 16px 40px;display:grid;gap:14px}}.card{{background:#111c30;border:1px solid #1e293b;border-radius:16px;padding:16px}}
h2{{font-size:13px;text-transform:uppercase;letter-spacing:.08em;color:#94a3b8;margin:0 0 10px}}
pre{{margin:0;white-space:pre-wrap;word-break:break-word;font:12.5px/1.6 ui-monospace,Consolas,monospace;color:#cbd5e1}}
.note{{font-size:13px;line-height:1.55;color:#94a3b8}}.pill{{display:inline-block;background:#0f172a;border:1px solid #1e293b;border-radius:8px;padding:6px 9px;font-size:12px;margin:0 6px 6px 0;color:#a7f3d0}}
.run{{width:100%;border:0;border-radius:12px;padding:14px;font-weight:700;font-size:15px;background:#10b981;color:#04130d}}
#out{{display:none;margin-top:10px}}#out.show{{display:block}}
</style></head><body>
<header><div class="badge">Vesper · Native AOT package</div><h1>{name}</h1><p class="sub">{pkg} · v{ver}</p></header>
<main>
<div class="card"><h2>About this build</h2><p class="note">This APK is the Vesper Android preview shell. It is signed and ready to install. It bundles your app details and Vesper source. In v0.1, Android runs a WebView preview shell; full native AOT execution on Android is not implemented yet. Use <code>vesper run</code> on desktop for native execution.</p></div>
<div class="card"><h2>Source bundled with this app</h2><pre>{src}</pre></div>
<div class="card"><h2>Package</h2><div><span class="pill">Android package: {pkg}</span><span class="pill">Version: v{ver}</span><span class="pill">AOT desktop builds: Windows, Linux, macOS</span></div></div>
</main></body></html>"#, name = name, pkg = pkg, ver = html_escape(version), src = src)
}

// ---------- macOS bundle ----------

fn build_mac_bundle(app_dir: &Path, app_name: &str, package: &str, version: &str, c_files: &[PathBuf], src_dir: &Path, work: &Path) -> Result<(), String> {
    let macos_dir = app_dir.join("Contents").join("MacOS");
    let res_dir = app_dir.join("Contents").join("Resources");
    fs::create_dir_all(&macos_dir).map_err(|e| e.to_string())?;
    fs::create_dir_all(&res_dir).map_err(|e| e.to_string())?;
    let exe_name = "VesperApp";
    let plist = format!(r#"<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0"><dict>
  <key>CFBundleName</key><string>{name}</string>
  <key>CFBundleDisplayName</key><string>{name}</string>
  <key>CFBundleIdentifier</key><string>{pkg}</string>
  <key>CFBundleVersion</key><string>{ver}</string>
  <key>CFBundleShortVersionString</key><string>{ver}</string>
  <key>CFBundleExecutable</key><string>{exe}</string>
  <key>CFBundlePackageType</key><string>APPL</string>
  <key>LSMinimumSystemVersion</key><string>11.0</string>
  <key>NSHighResolutionCapable</key><true/>
</dict></plist>
"#, name = xml_escape(app_name), pkg = xml_escape(package), ver = xml_escape(version), exe = exe_name);
    fs::write(app_dir.join("Contents").join("Info.plist"), plist).map_err(|e| e.to_string())?;
    let binary_out = macos_dir.join(exe_name);
    let mut built_native = false;
    let mut last_err = String::new();
    for target in ["x86_64-macos.11", "x86_64-macos"] {
        match native::compile_c_with_zig(c_files, &binary_out, target, src_dir, "2") {
            Ok(()) => { built_native = true; break; }
            Err(e) => last_err = e,
        }
    }
    if !built_native {
        // Fallback: build script inside the bundle (needs Zig or Clang on macOS).
        let script = format!("#!/bin/sh\n# Builds {name} natively on macOS with Zig (zig cc) and launches it.\nset -e\nHERE=\"$(cd \"$(dirname \"$0\")\" && pwd)\"\nSRC=\"$HERE/../Resources/src\"\nif command -v zig >/dev/null 2>&1; then\n  zig cc -O2 -std=gnu11 -w -I \"$SRC\" \"$SRC/app.c\" \"$SRC/vesper_runtime.c\" \"$SRC/vesper_http.c\" \"$SRC/vesper_ui.c\" -o \"$HERE/{exe}\" -lm -lpthread\n  exec \"$HERE/{exe}\" \"$@\"\nelse\n  echo \"This bundle was packaged without a prebuilt Mach-O binary ({err}). Install Zig or use a macOS machine with the Vesper toolchain.\"\n  exit 1\nfi\n", name = app_name.replace('"', "'"), exe = exe_name, err = first_line(&last_err).replace('"', "'"));
        let _ = fs::write(binary_out, script);
        let bundle_src = res_dir.join("src");
        fs::create_dir_all(&bundle_src).ok();
        for f in ["app.c", "vesper_runtime.h", "vesper_runtime.c", "vesper_http.c", "vesper_ui.c"] {
            fs::copy(src_dir.join(f), bundle_src.join(f)).ok();
        }
        let _ = work;
    }
    fs::write(res_dir.join("README.txt"), format!("{name} v{version}\n\nBuilt with Vesper. This bundle was generated by the Vesper AOT packager.\nOn macOS, the native UI runtime currently uses the console fallback; apps with ui/game windows run fully on Windows, and the Vesper Engine Studio works through your browser on every desktop OS.\n", name = app_name, version = version)).ok();
    Ok(())
}
