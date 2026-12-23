//! Lightweight Rust -> Vesper migration translator used by `vesper run file.rs`.
//! It translates common entry-level Rust constructs and leaves the rest for normal diagnostics.

pub fn rust_to_vesper(src: &str) -> String {
    let mut s = src.to_string();
    // Type translations.
    for (from, to) in [("&str", "string"), ("String", "string"), ("i64", "int"), ("i32", "int"), ("usize", "int"), ("f64", "float"), ("f32", "float"), ("bool", "bool")] {
        s = s.replace(from, to);
    }
    // Strip a `fn main() { ... }` wrapper if it is the whole program: replace the header and final brace.
    let trimmed = s.trim();
    if trimmed.starts_with("fn main()") {
        if let Some(open) = s.find('{') {
            if let Some(close) = s.rfind('}') {
                let mut body = s[open + 1..close].to_string();
                body = body.replace("let mut ", "var ").replace("let ", "let ");
                let converted = convert_println(&body);
                return format!("// Migrated from Rust by Vesper migration mode\n{}\n", converted);
            }
        }
    }
    let replaced = s.replace("let mut ", "var ");
    let _ = replaced;
    convert_println(&s)
}

fn convert_println(src: &str) -> String {
    let mut out = String::new();
    let mut rest = src;
    while let Some(idx) = rest.find("println!(") {
        out.push_str(&rest[..idx]);
        let after = &rest[idx + "println!(".len()..];
        // Find matching closing paren (simple scanner that respects strings).
        let mut depth = 1i32;
        let mut in_str = false;
        let mut esc = false;
        let mut end = None;
        for (i, ch) in after.char_indices() {
            if in_str {
                if esc { esc = false; }
                else if ch == '\\' { esc = true; }
                else if ch == '"' { in_str = false; }
            } else if ch == '"' { in_str = true; }
            else if ch == '(' { depth += 1; }
            else if ch == ')' { depth -= 1; if depth == 0 { end = Some(i); break; } }
        }
        let Some(end) = end else {
            out.push_str("println!(");
            rest = after;
            continue;
        };
        let inner = after[..end].trim();
        // Split top-level comma arguments.
        let mut args: Vec<String> = vec![];
        let mut cur = String::new();
        let mut in_str = false;
        let mut esc = false;
        let mut d = 0i32;
        for ch in inner.chars() {
            if in_str {
                cur.push(ch);
                if esc { esc = false; }
                else if ch == '\\' { esc = true; }
                else if ch == '"' { in_str = false; }
            } else if ch == '"' { in_str = true; cur.push(ch); }
            else if ch == '(' || ch == '[' || ch == '{' { d += 1; cur.push(ch); }
            else if ch == ')' || ch == ']' || ch == '}' { d -= 1; cur.push(ch); }
            else if ch == ',' && d == 0 { args.push(cur.trim().to_string()); cur.clear(); }
            else { cur.push(ch); }
        }
        if !cur.trim().is_empty() { args.push(cur.trim().to_string()); }
        let conv = if args.is_empty() {
            "print(\"\")".to_string()
        } else {
            let fmt = args[0].trim_matches('"');
            let mut pieces: Vec<String> = vec![];
            let mut rest_fmt = fmt;
            let mut arg_i = 1usize;
            while let Some(p) = rest_fmt.find("{}") {
                let lit = &rest_fmt[..p];
                if !lit.is_empty() { pieces.push(format!("\"{}\"", lit.replace('\\', "\\\\").replace('"', "\\\""))); }
                if arg_i < args.len() {
                    let a = args[arg_i].trim().trim_end_matches(".to_string()").trim_end_matches(".to_owned()");
                    pieces.push(format!("str({})", a));
                    arg_i += 1;
                }
                rest_fmt = &rest_fmt[p + 2..];
            }
            if !rest_fmt.is_empty() { pieces.push(format!("\"{}\"", rest_fmt.replace('\\', "\\\\").replace('"', "\\\""))); }
            if pieces.is_empty() { "print(\"\")".to_string() } else { format!("print({})", pieces.join(" + ")) }
        };
        out.push_str(&conv);
        rest = &after[end + 1..];
    }
    out.push_str(rest);
    out
}
