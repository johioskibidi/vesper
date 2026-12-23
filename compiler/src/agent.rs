//! Vesper AI Agent — OpenAI- and Anthropic-compatible coding assistant.
//! Uses the system `curl` binary for HTTPS so it works with any endpoint without extra Rust dependencies.

use std::env;
use std::fs;
use std::io::{self, BufRead, Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::json::{json_escape, Json};

const DEFAULT_BASE: &str = "https://api.openai.com/v1";
const DEFAULT_MODEL: &str = "gpt-4o-mini";

#[derive(Debug, Clone)]
struct AgentConfig {
    base_url: String,
    api_key: String,
    model: String,
    protocol: String, // auto | openai | anthropic
    reasoning: String, // low | medium | high | deep
}

impl Default for AgentConfig {
    fn default() -> Self {
        AgentConfig {
            base_url: DEFAULT_BASE.to_string(),
            api_key: String::new(),
            model: DEFAULT_MODEL.to_string(),
            protocol: "auto".to_string(),
            reasoning: "medium".to_string(),
        }
    }
}

fn home_dir() -> PathBuf {
    env::var_os("USERPROFILE").or_else(|| env::var_os("HOME")).map(PathBuf::from).unwrap_or_else(|| PathBuf::from("."))
}

fn config_path() -> PathBuf {
    home_dir().join(".vesper").join("agent.json")
}

fn load_config() -> AgentConfig {
    let mut cfg = AgentConfig::default();
    if let Ok(text) = fs::read_to_string(config_path()) {
        if let Ok(j) = Json::parse(&text) {
            if let Some(v) = j.get("base_url").and_then(|v| v.as_str()) { cfg.base_url = v.to_string(); }
            if let Some(v) = j.get("api_key").and_then(|v| v.as_str()) { cfg.api_key = v.to_string(); }
            if let Some(v) = j.get("model").and_then(|v| v.as_str()) { cfg.model = v.to_string(); }
            if let Some(v) = j.get("protocol").and_then(|v| v.as_str()) { cfg.protocol = v.to_string(); }
            if let Some(v) = j.get("reasoning").and_then(|v| v.as_str()) { cfg.reasoning = v.to_string(); }
        }
    }
    if let Ok(v) = env::var("VSP_AI_BASE_URL") { if !v.trim().is_empty() { cfg.base_url = v; } }
    if let Ok(v) = env::var("VSP_AI_API_KEY") { if !v.is_empty() { cfg.api_key = v; } }
    if let Ok(v) = env::var("VSP_AI_MODEL") { if !v.trim().is_empty() { cfg.model = v; } }
    if let Ok(v) = env::var("VSP_AI_PROTOCOL") { if !v.trim().is_empty() { cfg.protocol = v; } }
    if let Ok(v) = env::var("VSP_AI_REASONING") { if !v.trim().is_empty() { cfg.reasoning = v; } }
    cfg
}

fn save_config(cfg: &AgentConfig) -> Result<(), String> {
    let path = config_path();
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent).map_err(|e| format!("cannot create config folder: {}", e))?;
    }
    let text = format!(
        "{{\n  \"base_url\": {},\n  \"api_key\": {},\n  \"model\": {},\n  \"protocol\": {},\n  \"reasoning\": {}\n}}\n",
        json_escape(&cfg.base_url), json_escape(&cfg.api_key), json_escape(&cfg.model), json_escape(&cfg.protocol), json_escape(&cfg.reasoning)
    );
    fs::write(&path, text).map_err(|e| format!("cannot write {}: {}", path.display(), e))
}

fn mask_key(k: &str) -> String {
    if k.is_empty() { return "(none — optional for local models)".to_string(); }
    if k.len() <= 8 { return "********".to_string(); }
    format!("{}…{}", &k[..4], &k[k.len() - 4..])
}

fn print_config(cfg: &AgentConfig) {
    println!("Vesper AI Agent configuration ({})", config_path().display());
    println!("  Base URL:  {}", cfg.base_url);
    println!("  API Key:   {}", mask_key(&cfg.api_key));
    println!("  Model:     {}", cfg.model);
    println!("  Protocol:  {} (effective: {})", cfg.protocol, effective_protocol(cfg));
    println!("  Reasoning: {}", cfg.reasoning);
}

fn effective_protocol(cfg: &AgentConfig) -> &'static str {
    let p = cfg.protocol.to_lowercase();
    if p == "anthropic" { return "anthropic"; }
    if p == "openai" { return "openai"; }
    let b = cfg.base_url.to_lowercase();
    let m = cfg.model.to_lowercase();
    if b.contains("anthropic") || m.starts_with("claude") { "anthropic" } else { "openai" }
}

fn has_path_after_scheme(url: &str) -> bool {
    if let Some(pos) = url.find("://") {
        let rest = &url[pos + 3..];
        rest.contains('/')
    } else {
        false
    }
}

fn openai_base(base: &str) -> String {
    let mut b = base.trim().trim_end_matches('/').to_string();
    if b.ends_with("/chat/completions") {
        b.truncate(b.len() - "/chat/completions".len());
    } else if b.ends_with("/messages") {
        b.truncate(b.len() - "/messages".len());
    } else if b.ends_with("/models") {
        b.truncate(b.len() - "/models".len());
    }
    if !has_path_after_scheme(&b) {
        b.push_str("/v1");
    }
    b.trim_end_matches('/').to_string()
}

fn openai_url(base: &str, leaf: &str) -> String {
    format!("{}/{}", openai_base(base), leaf)
}

fn anthropic_url(base: &str, leaf: &str) -> String {
    let mut b = base.trim().trim_end_matches('/').to_string();
    if b.ends_with("/messages") {
        b.truncate(b.len() - "/messages".len());
    } else if b.ends_with("/models") {
        b.truncate(b.len() - "/models".len());
    }
    if !has_path_after_scheme(&b) {
        b.push_str("/v1");
    } else if !b.ends_with("/v1") {
        // Custom base URLs may already include a path prefix; append /v1 only when it looks like a bare versioned root.
        if b.contains("api.anthropic.com") {
            b.push_str("/v1");
        }
    }
    format!("{}/{}", b.trim_end_matches('/'), leaf)
}

fn curl_bin() -> String {
    env::var("VSP_CURL").ok().filter(|s| !s.trim().is_empty()).unwrap_or_else(|| "curl".to_string())
}

fn curl_request(method: &str, url: &str, headers: &[(String, String)], body: Option<&str>, timeout: u64) -> Result<(u16, String), String> {
    let mut cmd = Command::new(curl_bin());
    cmd.arg("-sS").arg("-L").arg("-m").arg(timeout.to_string()).arg("-X").arg(method);
    cmd.arg("-H").arg("Content-Type: application/json");
    for (k, v) in headers {
        let clean: String = v.chars().filter(|c| *c != '\n' && *c != '\r').collect();
        cmd.arg("-H").arg(format!("{}: {}", k, clean));
    }
    if let Ok(insecure) = env::var("VSP_AI_INSECURE") {
        if insecure == "1" { cmd.arg("-k"); }
    }
    cmd.arg("-w").arg("\n__VSP_HTTP_STATUS__:%{http_code}");
    if body.is_some() {
        cmd.arg("--data-binary").arg("@-");
    }
    cmd.arg(url);
    cmd.stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::piped());
    let mut child = cmd.spawn().map_err(|e| format!("cannot start '{}': {}. Install curl or set VSP_CURL.", curl_bin(), e))?;
    if let Some(b) = body {
        if let Some(mut stdin) = child.stdin.take() {
            stdin.write_all(b.as_bytes()).map_err(|e| format!("cannot send request body: {}", e))?;
        }
    }
    let out = child.wait_with_output().map_err(|e| format!("request failed: {}", e))?;
    if !out.status.success() {
        let err = String::from_utf8_lossy(&out.stderr);
        return Err(format!("network request failed: {}", err.trim()));
    }
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    let marker = "\n__VSP_HTTP_STATUS__:";
    let (body_text, status) = match text.rfind(marker) {
        Some(idx) => {
            let code = text[idx + marker.len()..].trim().parse::<u16>().unwrap_or(0);
            (text[..idx].to_string(), code)
        }
        None => (text.clone(), 0),
    };
    Ok((status, body_text))
}

fn api_error(status: u16, body: &str) -> String {
    let msg = Json::parse(body).ok().and_then(|j| j.path(&["error", "message"]).and_then(|v| v.as_str()).map(|s| s.to_string()))
        .or_else(|| Json::parse(body).ok().and_then(|j| j.get("message").and_then(|v| v.as_str()).map(|s| s.to_string())))
        .unwrap_or_else(|| {
            let t: String = body.chars().take(400).collect();
            if t.trim().is_empty() { "(empty response)".to_string() } else { t }
        });
    format!("API error (HTTP {}): {}", status, msg)
}

fn auth_headers(cfg: &AgentConfig, proto: &str) -> Vec<(String, String)> {
    if proto == "anthropic" {
        let mut h = vec![("anthropic-version".to_string(), "2023-06-01".to_string())];
        if !cfg.api_key.is_empty() { h.push(("x-api-key".to_string(), cfg.api_key.clone())); }
        h
    } else {
        let mut h = vec![];
        if !cfg.api_key.is_empty() { h.push(("Authorization".to_string(), format!("Bearer {}", cfg.api_key))); }
        h
    }
}

fn fetch_models(cfg: &AgentConfig) -> Result<Vec<String>, String> {
    let proto = effective_protocol(cfg);
    let url = if proto == "anthropic" { anthropic_url(&cfg.base_url, "models") } else { openai_url(&cfg.base_url, "models") };
    let headers = auth_headers(cfg, proto);
    let (status, body) = curl_request("GET", &url, &headers, None, 40)?;
    if !(200..300).contains(&status) {
        return Err(api_error(status, &body));
    }
    let json = Json::parse(&body).map_err(|e| format!("invalid JSON from models endpoint ({}): {}", url, e))?;
    let arr = json.get("data").and_then(|v| v.as_arr()).or_else(|| json.get("models").and_then(|v| v.as_arr()));
    let mut ids = vec![];
    if let Some(items) = arr {
        for it in items {
            let id = it.get("id").and_then(|v| v.as_str()).or_else(|| it.get("name").and_then(|v| v.as_str()));
            if let Some(id) = id {
                ids.push(id.to_string());
            }
        }
    }
    if ids.is_empty() {
        if let Some(msg) = json.get("error").and_then(|e| e.get("message")).and_then(|v| v.as_str()) {
            return Err(format!("models endpoint returned an error: {}", msg));
        }
        return Err(format!("no models found at {} (unexpected response shape)", url));
    }
    ids.sort();
    ids.dedup();
    Ok(ids)
}

fn cmd_models(cfg: &AgentConfig) -> i32 {
    match fetch_models(cfg) {
        Ok(models) => {
            println!("Available models at {} ({} found):", cfg.base_url, models.len());
            for (i, m) in models.iter().enumerate() {
                println!("  {:>3}. {}", i + 1, m);
            }
            0
        }
        Err(e) => {
            eprintln!("vesper agent: could not fetch models: {}", e);
            1
        }
    }
}

fn base64_encode(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity((data.len() + 2) / 3 * 4);
    let mut i = 0;
    while i < data.len() {
        let b0 = data[i] as u32;
        let b1 = if i + 1 < data.len() { data[i + 1] as u32 } else { 0 };
        let b2 = if i + 2 < data.len() { data[i + 2] as u32 } else { 0 };
        let v = (b0 << 16) | (b1 << 8) | b2;
        out.push(T[((v >> 18) & 63) as usize] as char);
        out.push(T[((v >> 12) & 63) as usize] as char);
        out.push(if i + 1 < data.len() { T[((v >> 6) & 63) as usize] as char } else { '=' });
        out.push(if i + 2 < data.len() { T[(v & 63) as usize] as char } else { '=' });
        i += 3;
    }
    out
}

fn mime_for(path: &Path) -> Option<&'static str> {
    match path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase().as_str() {
        "png" => Some("image/png"),
        "jpg" | "jpeg" => Some("image/jpeg"),
        "gif" => Some("image/gif"),
        "webp" => Some("image/webp"),
        _ => None,
    }
}

#[derive(Clone)]
struct ImageAttachment {
    mime: String,
    data: String, // base64
}

#[derive(Clone)]
struct Attachment {
    label: String,
    text: String,
}

fn add_file_attachment(path: &Path, attachments: &mut Vec<Attachment>) -> Result<(), String> {
    let meta = fs::metadata(path).map_err(|e| format!("cannot open {}: {}", path.display(), e))?;
    if meta.len() > 2 * 1024 * 1024 {
        return Err(format!("file {} is larger than 2 MB; attach a smaller file", path.display()));
    }
    let bytes = fs::read(path).map_err(|e| format!("cannot read {}: {}", path.display(), e))?;
    let text = String::from_utf8_lossy(&bytes).to_string();
    let label = path.file_name().and_then(|n| n.to_str()).unwrap_or("file").to_string();
    attachments.push(Attachment { label, text });
    Ok(())
}

fn add_image_attachment(path: &Path, images: &mut Vec<ImageAttachment>) -> Result<(), String> {
    let mime = mime_for(path).ok_or_else(|| format!("unsupported image type for {} (use PNG, JPEG, GIF, or WebP)", path.display()))?;
    let meta = fs::metadata(path).map_err(|e| format!("cannot open {}: {}", path.display(), e))?;
    if meta.len() > 12 * 1024 * 1024 {
        return Err(format!("image {} is larger than 12 MB", path.display()));
    }
    let bytes = fs::read(path).map_err(|e| format!("cannot read {}: {}", path.display(), e))?;
    images.push(ImageAttachment { mime: mime.to_string(), data: base64_encode(&bytes) });
    Ok(())
}

fn level_name(level: &str) -> &'static str {
    match level.to_lowercase().as_str() {
        "low" => "LOW",
        "medium" => "MEDIUM",
        "high" => "HIGH",
        "deep" => "DEEP",
        _ => "MEDIUM",
    }
}

fn system_prompt(level: &str) -> String {
    format!(
        "You are Vesper AI Agent, the integrated coding assistant for the Vesper programming language and Vesper Engine.\n\
You help users write, debug, refactor, and explain Vesper code. Be concrete and correct.\n\
Vesper quick facts:\n\
- Source files use .vsp; Vesper Engine projects use .vspep (INI-like: [project] name, entry, version, scripts; [window] width, height).\n\
- Ultra-simple syntax: `ui = enabled`, `fullscreentoggle(f11) = true`, `game = enable`, a standalone string or math expression prints itself, `playvideo(src)`, `playaudio(src)`, `playimage(src)`, `readfile(path_or_url)`, `writefile(path, data)`, `downloadfile(url)`, `openlan(port)`, `joinlan(host, port)`, `lansend(msg)`, `lanrecv()`.\n\
- UI: `window(title, width, height)`, `frame(x, y, width, height, color)`, `label(text, x, y, size, color, width, height)`, `button(text, x, y, width, height, callback, color, textcolor)`, `inputbox(placeholder, x, y, width, height, value)`, `textbox(text, x, y, width, height, readonly)`, `begincolumn(x, y, width, itemheight, gap)`, `beginrow(...)`, `endlayout()`, `onclick(widget, callback)`, `inputvalue(widget)`, `settext(widget, text)`, `setcolor(widget, color)`. Events run in callbacks like `fn() {{ ... }}`.\n\
- Game canvas: `gfx_loop(fn(dt) {{ ... }})`, `gfx_clear(color)`, `gfx_rect`, `gfx_circle`, `gfx_line`, `gfx_poly`, `gfx_text`, `gfx_key(w)`, `gfx_mousex()`, `gfx_mousey()`, `gfxwidth()`, `gfxheight()`, `gfx_quit()`.\n\
- Full language: `fn`, `let` (immutable), `var` (mutable), `const`, `struct`, `class` with `init`, `extends`, `implements`, `interface`, generics `fn id<T>(x: T) -> T`, `List<T>` via `new List<int>()` with push/pop/get/set/len/clear/join, `async fn` + `await`, `spawn(fn() {{ ... }})` + `await`, `unsafe {{ ... }}` blocks with `alloc`, `free`, pointer types `*int`, `&x`, `*p`, `as` casts. Imports: `import \"path.vsp\"`.\n\
- Concurrency: `mutex()`, `lock(m)`, `unlock(m)`. Networking: `httpget`, `httppost`, `httprequest(method, url, headers, body)`. Crypto: `sha256`, `sha512`, `hmacsha256`, `pbkdf2`, `base64encode`, `base64decode`, `randomhex`, `uuid`. JSON: `jsonget`, `jsonstr`, `jsonint`, `jsonfloat`, `jsonbool`, `jsonarraylen`, `jsonarrayget`, `jsonescape`.\n\
- Be honest about v0.1 limits: Android APK is a WebView preview shell, Linux/macOS UI uses a console fallback, and the Vesper Engine Studio is not an AAA game engine. Do not invent unsupported features.\n\
Reasoning level: {}. Think carefully before answering. For refactors, show complete changed code and explain why. For debugging, name the likely cause first, then give the smallest fix.",
        level_name(level)
    )
}

fn build_openai_body(cfg: &AgentConfig, history: &[(String, String)], user_text: &str, images: &[ImageAttachment]) -> Json {
    let mut messages: Vec<Json> = vec![];
    messages.push(Json::obj(vec![("role", Json::Str("system".into())), ("content", Json::Str(system_prompt(&cfg.reasoning)))]));
    for (role, text) in history {
        messages.push(Json::obj(vec![("role", Json::Str(role.clone())), ("content", Json::Str(text.clone()))]));
    }
    if images.is_empty() {
        messages.push(Json::obj(vec![("role", Json::Str("user".into())), ("content", Json::Str(user_text.to_string()))]));
    } else {
        let mut content = vec![Json::obj(vec![("type", Json::Str("text".into())), ("text", Json::Str(user_text.to_string()))])];
        for img in images {
            content.push(Json::obj(vec![
                ("type", Json::Str("image_url".into())),
                ("image_url", Json::obj(vec![("url", Json::Str(format!("data:{};base64,{}", img.mime, img.data)))])),
            ]));
        }
        messages.push(Json::obj(vec![("role", Json::Str("user".into())), ("content", Json::Arr(content))]));
    }
    let mut fields = vec![
        ("model", Json::Str(cfg.model.clone())),
        ("messages", Json::Arr(messages)),
    ];
    let lower_base = cfg.base_url.to_lowercase();
    let lower_model = cfg.model.to_lowercase();
    let supports_effort = lower_base.contains("api.openai.com") || lower_model.starts_with("o1") || lower_model.starts_with("o3") || lower_model.starts_with("o4") || lower_model.starts_with("gpt-5");
    if supports_effort {
        let effort = match cfg.reasoning.to_lowercase().as_str() { "low" => "low", "medium" => "medium", "high" | "deep" => "high", _ => "medium" };
        fields.push(("reasoning_effort", Json::Str(effort.into())));
    }
    Json::obj(fields)
}

fn build_anthropic_body(cfg: &AgentConfig, history: &[(String, String)], user_text: &str, images: &[ImageAttachment]) -> Json {
    let mut messages: Vec<Json> = vec![];
    for (role, text) in history {
        let r = if role == "assistant" { "assistant" } else { "user" };
        messages.push(Json::obj(vec![("role", Json::Str(r.into())), ("content", Json::Str(text.clone()))]));
    }
    let mut content: Vec<Json> = vec![];
    for img in images {
        content.push(Json::obj(vec![
            ("type", Json::Str("image".into())),
            ("source", Json::obj(vec![
                ("type", Json::Str("base64".into())),
                ("media_type", Json::Str(img.mime.clone())),
                ("data", Json::Str(img.data.clone())),
            ])),
        ]));
    }
    content.push(Json::obj(vec![("type", Json::Str("text".into())), ("text", Json::Str(user_text.to_string()))]));
    messages.push(Json::obj(vec![("role", Json::Str("user".into())), ("content", Json::Arr(content))]));
    let max_tokens = match cfg.reasoning.to_lowercase().as_str() { "low" => 1536, "medium" => 3072, "high" => 6144, _ => 8192 };
    // Anthropic compatibility: when extended thinking is requested on native Anthropic endpoints, enable it with a valid budget.
    let lower_base = cfg.base_url.to_lowercase();
    let lower_model = cfg.model.to_lowercase();
    let native = lower_base.contains("api.anthropic.com") && lower_model.starts_with("claude");
    let mut fields = vec![
        ("model", Json::Str(cfg.model.clone())),
        ("max_tokens", Json::Num(max_tokens as f64)),
        ("system", Json::Str(system_prompt(&cfg.reasoning))),
        ("messages", Json::Arr(messages)),
    ];
    if native && (cfg.reasoning.eq_ignore_ascii_case("high") || cfg.reasoning.eq_ignore_ascii_case("deep")) {
        let budget = if cfg.reasoning.eq_ignore_ascii_case("deep") { 4096 } else { 2048 };
        fields.push(("thinking", Json::obj(vec![("type", Json::Str("enabled".into())), ("budget_tokens", Json::Num(budget as f64))])));
    }
    Json::obj(fields)
}

fn parse_openai_response(json: &Json) -> Result<String, String> {
    if let Some(msg) = json.path(&["error", "message"]).and_then(|v| v.as_str()) {
        return Err(format!("API error: {}", msg));
    }
    let content = json.path(&["choices", "0", "message", "content"]);
    match content {
        Some(Json::Str(s)) => Ok(s.clone()),
        Some(Json::Arr(parts)) => {
            let mut out = String::new();
            for p in parts {
                if let Some(t) = p.get("text").and_then(|v| v.as_str()) { out.push_str(t); }
            }
            if out.is_empty() { Err("the model returned an empty response".into()) } else { Ok(out) }
        }
        _ => {
            if let Some(t) = json.path(&["choices", "0", "text"]).and_then(|v| v.as_str()) { return Ok(t.to_string()); }
            if let Some(reason) = json.path(&["choices", "0", "message", "reasoning_content"]).and_then(|v| v.as_str()) {
                return Ok(format!("(No final answer content; model reasoning only:)\n{}", reason));
            }
            Err(format!("unexpected response shape: {}", json.stringify().chars().take(300).collect::<String>()))
        }
    }
}

fn parse_anthropic_response(json: &Json) -> Result<String, String> {
    if let Some(msg) = json.path(&["error", "message"]).and_then(|v| v.as_str()) {
        return Err(format!("API error: {}", msg));
    }
    let mut out = String::new();
    if let Some(items) = json.get("content").and_then(|v| v.as_arr()) {
        for b in items {
            if b.get("type").and_then(|v| v.as_str()) == Some("text") {
                if let Some(t) = b.get("text").and_then(|v| v.as_str()) { out.push_str(t); }
            }
        }
    }
    if out.is_empty() { Err(format!("unexpected response shape: {}", json.stringify().chars().take(300).collect::<String>())) } else { Ok(out) }
}

fn chat_turn(cfg: &AgentConfig, history: &[(String, String)], prompt: &str, attachments: &[Attachment], images: &[ImageAttachment]) -> Result<String, String> {
    let mut user_text = prompt.trim().to_string();
    for a in attachments {
        user_text.push_str(&format!("\n\n--- Attached file: {} ---\n```\n{}\n```\n", a.label, a.text));
    }
    if user_text.trim().is_empty() {
        return Err("no prompt or attachments were given".into());
    }
    let proto = effective_protocol(cfg);
    let headers = auth_headers(cfg, proto);
    let (url, body) = if proto == "anthropic" {
        (anthropic_url(&cfg.base_url, "messages"), build_anthropic_body(cfg, history, &user_text, images).stringify())
    } else {
        (openai_url(&cfg.base_url, "chat/completions"), build_openai_body(cfg, history, &user_text, images).stringify())
    };
    let (status, resp) = curl_request("POST", &url, &headers, Some(&body), 240)?;
    if !(200..300).contains(&status) {
        return Err(api_error(status, &resp));
    }
    let json = Json::parse(&resp).map_err(|e| format!("invalid JSON from {}: {} (body: {})", url, e, resp.chars().take(200).collect::<String>()))?;
    if proto == "anthropic" { parse_anthropic_response(&json) } else { parse_openai_response(&json) }
}

fn setup(cfg: &mut AgentConfig) -> i32 {
    println!("Vesper AI Agent setup (press Enter to keep the current value)");
    let prompt = |label: &str, current: &str, secret: bool| -> String {
        if secret {
            print!("  {} [{}]: ", label, mask_key(current));
        } else {
            print!("  {} [{}]: ", label, current);
        }
        let _ = io::stdout().flush();
        let mut line = String::new();
        match io::stdin().read_line(&mut line) {
            Ok(0) | Err(_) => current.to_string(),
            Ok(_) => {
                let t = line.trim_end_matches(['\r', '\n']);
                if t.is_empty() { current.to_string() } else { t.to_string() }
            }
        }
    };
    cfg.base_url = prompt("Base URL (OpenAI- or Anthropic-compatible)", &cfg.base_url, false);
    println!("  API Key is optional for local models. Leave blank to keep the current key.");
    cfg.api_key = prompt("API Key", &cfg.api_key, true);
    cfg.model = prompt("Model", &cfg.model, false);
    let p = prompt("Protocol (auto, openai, anthropic)", &cfg.protocol, false).to_lowercase();
    cfg.protocol = match p.as_str() { "auto" | "openai" | "anthropic" => p, _ => { eprintln!("  unknown protocol '{}'; keeping auto", p); "auto".to_string() } };
    let r = prompt("Reasoning level (low, medium, high, deep)", &cfg.reasoning, false).to_lowercase();
    cfg.reasoning = match r.as_str() { "low" | "medium" | "high" | "deep" => r, _ => { eprintln!("  unknown reasoning level '{}'; keeping medium", r); "medium".to_string() } };
    match save_config(cfg) {
        Ok(()) => {
            println!("Saved to {}", config_path().display());
            println!("Tip: run `vesper agent --models` to fetch model names from the endpoint.");
            0
        }
        Err(e) => { eprintln!("vesper agent: {}", e); 1 }
    }
}

fn print_agent_help() {
    println!("Vesper AI Agent");
    println!("  vesper agent [prompt...] [options]       One-shot prompt, or interactive chat when no prompt is given");
    println!("  vesper agent --setup                     Configure Base URL, API Key (optional), Model, Protocol, Reasoning");
    println!("  vesper agent --models                    Fetch and list models from the configured endpoint");
    println!("  vesper agent --config                    Show current settings");
    println!("Options: --base-url URL --api-key KEY --model NAME --protocol auto|openai|anthropic");
    println!("         --reasoning low|medium|high|deep --file PATH --image PATH --chat");
    println!("In chat: /models /model NAME /reasoning LEVEL /attach PATH /image PATH /clear /config /exit");
    println!("Config file: {}", config_path().display());
}

pub fn run(args: &[String]) -> i32 {
    let mut cfg = load_config();
    if args.iter().any(|a| a == "--help" || a == "-h") {
        print_agent_help();
        return 0;
    }
    if args.iter().any(|a| a == "--setup" || a == "setup" || a == "--configure" || a == "--config-setup") {
        return setup(&mut cfg);
    }
    let mut prompt_parts: Vec<String> = vec![];
    let mut files: Vec<String> = vec![];
    let mut image_paths: Vec<String> = vec![];
    let mut force_chat = false;
    let mut i = 0usize;
    while i < args.len() {
        match args[i].as_str() {
            "--base-url" => { i += 1; if i < args.len() { cfg.base_url = args[i].clone(); } else { eprintln!("vesper agent: --base-url needs a value"); return 2; } }
            "--api-key" => { i += 1; if i < args.len() { cfg.api_key = args[i].clone(); } else { eprintln!("vesper agent: --api-key needs a value"); return 2; } }
            "--model" | "-m" => { i += 1; if i < args.len() { cfg.model = args[i].clone(); } else { eprintln!("vesper agent: --model needs a value"); return 2; } }
            "--protocol" => { i += 1; if i < args.len() { cfg.protocol = args[i].to_lowercase(); } else { eprintln!("vesper agent: --protocol needs a value"); return 2; } }
            "--reasoning" | "--reasoning-level" => {
                i += 1;
                if i < args.len() {
                    let r = args[i].to_lowercase();
                    if !["low", "medium", "high", "deep"].contains(&r.as_str()) { eprintln!("vesper agent: reasoning must be low, medium, high, or deep"); return 2; }
                    cfg.reasoning = r;
                } else { eprintln!("vesper agent: --reasoning needs a value"); return 2; }
            }
            "--file" | "-f" | "--attach" => { i += 1; if i < args.len() { files.push(args[i].clone()); } else { eprintln!("vesper agent: --file needs a path"); return 2; } }
            "--image" | "-i" => { i += 1; if i < args.len() { image_paths.push(args[i].clone()); } else { eprintln!("vesper agent: --image needs a path"); return 2; } }
            "--chat" => force_chat = true,
            "--config" => { print_config(&cfg); return 0; }
            "--models" | "--fetch-models" => {
                if !files.is_empty() || !image_paths.is_empty() { /* model listing ignores attachments */ }
                return cmd_models(&cfg);
            }
            "--help" | "-h" => { print_agent_help(); return 0; }
            other if other.starts_with("--") => { eprintln!("vesper agent: unknown option '{}'", other); return 2; }
            other => prompt_parts.push(other.to_string()),
        }
        i += 1;
    }
    if !["auto", "openai", "anthropic"].contains(&cfg.protocol.as_str()) {
        eprintln!("vesper agent: protocol must be auto, openai, or anthropic");
        return 2;
    }
    let mut attachments: Vec<Attachment> = vec![];
    for f in &files {
        if let Err(e) = add_file_attachment(Path::new(f), &mut attachments) { eprintln!("vesper agent: {}", e); return 1; }
    }
    let mut images: Vec<ImageAttachment> = vec![];
    for p in &image_paths {
        if let Err(e) = add_image_attachment(Path::new(p), &mut images) { eprintln!("vesper agent: {}", e); return 1; }
    }
    let prompt = prompt_parts.join(" ");
    if !prompt.trim().is_empty() && !force_chat {
        if prompt == "models" && args.is_empty() { return cmd_models(&cfg); }
        match chat_turn(&cfg, &[], &prompt, &attachments, &images) {
            Ok(ans) => { println!("{}", ans); 0 }
            Err(e) => { eprintln!("vesper agent: {}", e); 1 }
        }
    } else {
        interactive_chat(cfg, &prompt, &mut attachments, &mut images)
    }
}

fn interactive_chat(mut cfg: AgentConfig, first_prompt: &str, pending_files: &mut Vec<Attachment>, pending_images: &mut Vec<ImageAttachment>) -> i32 {
    println!("Vesper AI Agent — interactive chat");
    println!("Endpoint: {} | Protocol: {} | Model: {} | Reasoning: {}", cfg.base_url, effective_protocol(&cfg), cfg.model, cfg.reasoning);
    println!("Type /help for commands, /exit to quit. Attach files with /attach path or /image path.");
    let mut history: Vec<(String, String)> = vec![];
    let stdin = io::stdin();
    let mut lines = stdin.lock().lines();
    let mut queue: Vec<String> = vec![];
    if !first_prompt.trim().is_empty() { queue.push(first_prompt.to_string()); }
    loop {
        let line = if let Some(q) = queue.pop() {
            println!("you> {}", q);
            q
        } else {
            print!("you> ");
            let _ = io::stdout().flush();
            match lines.next() {
                Some(Ok(l)) => l,
                _ => break,
            }
        };
        let t = line.trim();
        if t.is_empty() { continue; }
        if t.starts_with('/') {
            let mut parts = t.splitn(2, char::is_whitespace);
            let cmd = parts.next().unwrap_or("");
            let rest = parts.next().unwrap_or("").trim();
            match cmd {
                "/exit" | "/quit" => break,
                "/help" => {
                    println!("Commands: /models  /model NAME  /reasoning low|medium|high|deep  /attach PATH  /image PATH  /clear  /config  /exit");
                }
                "/clear" => { history.clear(); println!("(history cleared)"); }
                "/models" => {
                    match fetch_models(&cfg) {
                        Ok(models) => {
                            println!("Available models ({}):", models.len());
                            for (idx, m) in models.iter().take(60).enumerate() { println!("  {:>3}. {}", idx + 1, m); }
                        }
                        Err(e) => eprintln!("{}", e),
                    }
                }
                "/model" => { if rest.is_empty() { println!("model = {}", cfg.model); } else { cfg.model = rest.to_string(); println!("model = {}", cfg.model); } }
                "/reasoning" => {
                    let r = rest.to_lowercase();
                    if ["low", "medium", "high", "deep"].contains(&r.as_str()) { cfg.reasoning = r; println!("reasoning = {}", cfg.reasoning); }
                    else if rest.is_empty() { println!("reasoning = {}", cfg.reasoning); }
                    else { eprintln!("reasoning must be low, medium, high, or deep"); }
                }
                "/attach" => {
                    if rest.is_empty() { eprintln!("usage: /attach PATH"); }
                    else { match add_file_attachment(Path::new(rest), pending_files) { Ok(()) => println!("attached file: {}", rest), Err(e) => eprintln!("{}", e) } }
                }
                "/image" => {
                    if rest.is_empty() { eprintln!("usage: /image PATH"); }
                    else { match add_image_attachment(Path::new(rest), pending_images) { Ok(()) => println!("attached image: {}", rest), Err(e) => eprintln!("{}", e) } }
                }
                "/config" => print_config(&cfg),
                other => eprintln!("unknown command {} (try /help)", other),
            }
            continue;
        }
        let mut show_text = t.to_string();
        for a in pending_files.iter() { show_text.push_str(&format!("\n[attached file: {}]", a.label)); }
        if !pending_images.is_empty() { show_text.push_str(&format!("\n[{} image(s) attached]", pending_images.len())); }
        match chat_turn(&cfg, &history, t, pending_files, pending_images) {
            Ok(ans) => {
                println!("\nvesper> {}\n", ans);
                history.push(("user".to_string(), show_text));
                history.push(("assistant".to_string(), ans));
                pending_files.clear();
                pending_images.clear();
                if history.len() > 24 { history.drain(0..history.len() - 24); }
            }
            Err(e) => eprintln!("vesper agent: {}", e),
        }
    }
    0
}
