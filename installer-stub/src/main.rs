//! Vesper self-extracting Windows installer.
//! Archive layout: [this stub .exe][payload entries][payload_len: u64 LE][VSPK1\0\0\0]
//! Entry layout: [path_len: u32 LE][path utf8][data_len: u32 LE][data]
//! `install.txt` inside the payload is the manifest:
//!   name=App Name
//!   exe=app.exe
//!   shortcut=Shortcut Name
//!   addpath=1
//!   launch=1

use std::env;
use std::fs;
use std::io::{Read, Seek, SeekFrom, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

const MAGIC: &[u8; 8] = b"VSPK1\0\0\0";
const FOOTER: usize = 16;

fn fail(msg: &str) -> ! {
    eprintln!("\n[Vesper Installer] ERROR: {}", msg);
    if !silent() {
        eprintln!("Press Enter to close...");
        let mut s = String::new();
        let _ = std::io::stdin().read_line(&mut s);
    }
    std::process::exit(1);
}

fn args_vec() -> Vec<String> {
    env::args().skip(1).collect()
}
fn silent() -> bool {
    args_vec().iter().any(|a| a.eq_ignore_ascii_case("/S") || a.eq_ignore_ascii_case("--silent") || a == "-s")
}
fn dir_arg() -> Option<String> {
    for a in args_vec() {
        for p in ["/dir=", "/D=", "--dir=", "--dir="] {
            if a.to_ascii_lowercase().starts_with(&p.to_ascii_lowercase()) {
                return Some(a[p.len()..].trim_matches('"').to_string());
            }
        }
    }
    None
}

struct Entry {
    path: String,
    data: Vec<u8>,
}

fn read_payload(exe: &Path) -> Result<Vec<Entry>, String> {
    let mut f = fs::File::open(exe).map_err(|e| format!("cannot open installer: {}", e))?;
    let total = f.metadata().map_err(|e| e.to_string())?.len();
    if total < FOOTER as u64 {
        return Err("installer file is too small or corrupted".into());
    }
    let mut footer = [0u8; FOOTER];
    f.seek(SeekFrom::End(-(FOOTER as i64))).map_err(|e| e.to_string())?;
    f.read_exact(&mut footer).map_err(|e| e.to_string())?;
    if &footer[8..16] != MAGIC {
        return Err("installer payload signature not found (this file has no embedded app)".into());
    }
    let plen = u64::from_le_bytes(footer[0..8].try_into().unwrap());
    if plen > total || plen > 4 * 1024 * 1024 * 1024 {
        return Err("installer payload length is invalid".into());
    }
    let start = total - FOOTER as u64 - plen;
    f.seek(SeekFrom::Start(start)).map_err(|e| e.to_string())?;
    let mut payload = vec![0u8; plen as usize];
    f.read_exact(&mut payload).map_err(|e| e.to_string())?;
    let mut entries = vec![];
    let mut pos = 0usize;
    while pos + 8 <= payload.len() {
        let pl = u32::from_le_bytes(payload[pos..pos + 4].try_into().unwrap()) as usize;
        pos += 4;
        if pos + pl + 4 > payload.len() {
            return Err("corrupt payload entry header".into());
        }
        let path = String::from_utf8_lossy(&payload[pos..pos + pl]).to_string();
        pos += pl;
        let dl = u32::from_le_bytes(payload[pos..pos + 4].try_into().unwrap()) as usize;
        pos += 4;
        if pos + dl > payload.len() {
            return Err("corrupt payload entry data".into());
        }
        let data = payload[pos..pos + dl].to_vec();
        pos += dl;
        entries.push(Entry { path, data });
    }
    Ok(entries)
}

fn safe_join(base: &Path, rel: &str) -> Result<PathBuf, String> {
    let norm = rel.replace('\\', "/");
    if norm.starts_with('/') || norm.contains(':') {
        return Err(format!("unsafe path in payload: {}", rel));
    }
    let mut out = base.to_path_buf();
    for part in norm.split('/') {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." {
            return Err(format!("unsafe path in payload: {}", rel));
        }
        out.push(part);
    }
    Ok(out)
}

fn ps_quote(s: &str) -> String {
    format!("'{}'", s.replace('\'', "''"))
}

fn run_powershell(script: &str) {
    let tmp = env::temp_dir().join(format!("vesper-install-{}.ps1", std::process::id()));
    if fs::write(&tmp, script).is_ok() {
        let _ = Command::new("powershell.exe")
            .args(["-NoProfile", "-ExecutionPolicy", "Bypass", "-File"])
            .arg(&tmp)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
        let _ = fs::remove_file(&tmp);
    }
}

fn create_shortcut(lnk: &Path, target: &Path, workdir: &Path, description: &str) {
    if let Some(parent) = lnk.parent() {
        let _ = fs::create_dir_all(parent);
    }
    let script = format!(
        "$ws = New-Object -ComObject WScript.Shell\r\n$s = $ws.CreateShortcut({})\r\n$s.TargetPath = {}\r\n$s.WorkingDirectory = {}\r\n$s.Description = {}\r\n$s.Save()\r\n",
        ps_quote(&lnk.to_string_lossy()),
        ps_quote(&target.to_string_lossy()),
        ps_quote(&workdir.to_string_lossy()),
        ps_quote(description)
    );
    run_powershell(&script);
}

fn add_to_user_path(dir: &Path) {
    let script = format!(
        "$dir = {}\r\n$p = [Environment]::GetEnvironmentVariable('Path', 'User')\r\nif ($null -eq $p) {{ $p = '' }}\r\n$parts = $p -split ';' | Where-Object {{ $_ -ne '' }}\r\nif ($parts -notcontains $dir) {{ $new = (@($parts) + $dir) -join ';'; [Environment]::SetEnvironmentVariable('Path', $new, 'User') }}\r\n",
        ps_quote(&dir.to_string_lossy())
    );
    run_powershell(&script);
}

fn main() {
    let exe = env::current_exe().unwrap_or_else(|_| PathBuf::from("installer.exe"));
    let entries = match read_payload(&exe) {
        Ok(e) => e,
        Err(e) => fail(&e),
    };
    let mut name = "Vesper App".to_string();
    let mut exe_name = String::new();
    let mut shortcut = String::new();
    let mut addpath = false;
    let mut launch = true;
    for e in &entries {
        if e.path == "install.txt" {
            let text = String::from_utf8_lossy(&e.data);
            for line in text.lines() {
                let line = line.trim();
                if line.is_empty() || line.starts_with('#') {
                    continue;
                }
                if let Some(eq) = line.find('=') {
                    let k = line[..eq].trim().to_ascii_lowercase();
                    let v = line[eq + 1..].trim().to_string();
                    match k.as_str() {
                        "name" => name = v,
                        "exe" => exe_name = v,
                        "shortcut" => shortcut = v,
                        "addpath" => addpath = v == "1" || v.eq_ignore_ascii_case("true"),
                        "launch" => launch = v == "1" || v.eq_ignore_ascii_case("true"),
                        _ => {}
                    }
                }
            }
        }
    }
    if shortcut.is_empty() {
        shortcut = name.clone();
    }
    let local = env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(|| env::temp_dir());
    let mut install_dir = match dir_arg() {
        Some(d) => PathBuf::from(d),
        None => local.join("VesperApps").join(name.replace(|c: char| !c.is_ascii_alphanumeric() && c != ' ' && c != '-' && c != '_', "_")),
    };
    let interactive = !silent();
    println!("============================================================");
    println!(" {} — Vesper Installer", name);
    println!("============================================================");
    println!(" Install folder: {}", install_dir.display());
    if interactive {
        println!();
        print!("Press Enter to install, or type another folder: ");
        let _ = std::io::stdout().flush();
        let mut input = String::new();
        let _ = std::io::stdin().read_line(&mut input);
        let input = input.trim();
        if !input.is_empty() {
            let chosen = PathBuf::from(input.trim_matches('"'));
            if chosen.as_os_str().is_empty() {
                fail("install folder cannot be empty");
            }
            install_dir = chosen;
        }
    }
    if let Err(e) = fs::create_dir_all(&install_dir) {
        fail(&format!("cannot create install folder: {}", e));
    }
    let mut count = 0usize;
    for e in &entries {
        if e.path == "install.txt" {
            continue;
        }
        let target = match safe_join(&install_dir, &e.path) {
            Ok(t) => t,
            Err(err) => fail(&err),
        };
        if let Some(parent) = target.parent() {
            if let Err(err) = fs::create_dir_all(parent) {
                fail(&format!("cannot create {}: {}", parent.display(), err));
            }
        }
        if let Err(err) = fs::write(&target, &e.data) {
            fail(&format!("cannot write {}: {}", target.display(), err));
        }
        count += 1;
    }
    println!(" Installed {} file(s).", count);

    let target_exe = if exe_name.is_empty() { None } else { Some(install_dir.join(&exe_name)) };
    if let Some(t) = &target_exe {
        if t.exists() {
            let start_menu = env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(env::temp_dir).join("Microsoft").join("Windows").join("Start Menu").join("Programs");
            create_shortcut(&start_menu.join(format!("{}.lnk", shortcut)), t, &install_dir, &name);
            if let Some(desktop) = env::var_os("USERPROFILE").map(PathBuf::from) {
                let d = desktop.join("Desktop").join(format!("{}.lnk", shortcut));
                if d.parent().map(|p| p.exists()).unwrap_or(false) {
                    create_shortcut(&d, t, &install_dir, &name);
                }
            }
            println!(" Created Start Menu and Desktop shortcuts for \"{}\".", shortcut);
        }
    }
    if addpath {
        add_to_user_path(&install_dir);
        println!(" Added install folder to your user PATH (open a new terminal to use it).");
    }
    println!(" Installation complete.");
    if interactive && launch {
        if let Some(t) = &target_exe {
            if t.exists() {
                println!();
                print!("Launch {} now? [Y/n] ", name);
                let _ = std::io::stdout().flush();
                let mut ans = String::new();
                let _ = std::io::stdin().read_line(&mut ans);
                let ans = ans.trim().to_ascii_lowercase();
                if ans.is_empty() || ans == "y" || ans == "yes" {
                    let _ = Command::new(t).current_dir(&install_dir).spawn();
                }
            }
        }
    }
}
