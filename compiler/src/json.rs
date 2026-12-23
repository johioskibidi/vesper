//! Minimal JSON parser/serializer (std-only) used by the Vesper AI Agent.

#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Num(f64),
    Str(String),
    Arr(Vec<Json>),
    Obj(Vec<(String, Json)>),
}

impl Json {
    pub fn obj(fields: Vec<(&str, Json)>) -> Json {
        Json::Obj(fields.into_iter().map(|(k, v)| (k.to_string(), v)).collect())
    }
    pub fn get(&self, key: &str) -> Option<&Json> {
        if let Json::Obj(items) = self {
            items.iter().rev().find(|(k, _)| k == key).map(|(_, v)| v)
        } else {
            None
        }
    }
    pub fn as_str(&self) -> Option<&str> {
        if let Json::Str(s) = self { Some(s) } else { None }
    }
    pub fn as_f64(&self) -> Option<f64> {
        if let Json::Num(n) = self { Some(*n) } else { None }
    }
    pub fn as_bool(&self) -> Option<bool> {
        if let Json::Bool(b) = self { Some(*b) } else { None }
    }
    pub fn as_arr(&self) -> Option<&Vec<Json>> {
        if let Json::Arr(a) = self { Some(a) } else { None }
    }
    pub fn at(&self, index: usize) -> Option<&Json> {
        self.as_arr().and_then(|a| a.get(index))
    }
    pub fn path(&self, keys: &[&str]) -> Option<&Json> {
        let mut cur = self;
        for k in keys {
            if let Ok(i) = k.parse::<usize>() {
                cur = cur.at(i)?;
            } else {
                cur = cur.get(k)?;
            }
        }
        Some(cur)
    }
    pub fn stringify(&self) -> String {
        let mut s = String::new();
        self.write(&mut s);
        s
    }
    fn write(&self, out: &mut String) {
        match self {
            Json::Null => out.push_str("null"),
            Json::Bool(b) => out.push_str(if *b { "true" } else { "false" }),
            Json::Num(n) => {
                if n.fract() == 0.0 && n.abs() < 9e15 {
                    out.push_str(&format!("{}", *n as i64));
                } else {
                    out.push_str(&format!("{}", n));
                }
            }
            Json::Str(s) => write_json_string(s, out),
            Json::Arr(items) => {
                out.push('[');
                for (i, v) in items.iter().enumerate() {
                    if i > 0 { out.push(','); }
                    v.write(out);
                }
                out.push(']');
            }
            Json::Obj(items) => {
                out.push('{');
                for (i, (k, v)) in items.iter().enumerate() {
                    if i > 0 { out.push(','); }
                    write_json_string(k, out);
                    out.push(':');
                    v.write(out);
                }
                out.push('}');
            }
        }
    }
    pub fn parse(input: &str) -> Result<Json, String> {
        let chars: Vec<char> = input.chars().collect();
        let mut p = JParser { c: chars, i: 0 };
        p.ws();
        let v = p.value()?;
        p.ws();
        if p.i < p.c.len() {
            return Err(format!("unexpected trailing JSON at position {}", p.i));
        }
        Ok(v)
    }
}

pub fn write_json_string(s: &str, out: &mut String) {
    out.push('"');
    for ch in s.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0c}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
}

pub fn json_escape(s: &str) -> String {
    let mut out = String::new();
    write_json_string(s, &mut out);
    out
}

struct JParser {
    c: Vec<char>,
    i: usize,
}

impl JParser {
    fn ws(&mut self) {
        while self.i < self.c.len() && self.c[self.i].is_whitespace() {
            self.i += 1;
        }
    }
    fn peek(&self) -> Option<char> { self.c.get(self.i).copied() }
    fn bump(&mut self) -> Option<char> {
        let ch = self.peek();
        if ch.is_some() { self.i += 1; }
        ch
    }
    fn value(&mut self) -> Result<Json, String> {
        self.ws();
        match self.peek() {
            None => Err("unexpected end of JSON".into()),
            Some('{') => self.object(),
            Some('[') => self.array(),
            Some('"') => Ok(Json::Str(self.string()?)),
            Some('t') => { self.literal("true")?; Ok(Json::Bool(true)) }
            Some('f') => { self.literal("false")?; Ok(Json::Bool(false)) }
            Some('n') => { self.literal("null")?; Ok(Json::Null) }
            Some(c) if c == '-' || c.is_ascii_digit() => self.number(),
            Some(c) => Err(format!("unexpected character '{}' in JSON", c)),
        }
    }
    fn literal(&mut self, lit: &str) -> Result<(), String> {
        for ch in lit.chars() {
            if self.bump() != Some(ch) {
                return Err(format!("invalid JSON literal, expected {}", lit));
            }
        }
        Ok(())
    }
    fn string(&mut self) -> Result<String, String> {
        if self.bump() != Some('"') {
            return Err("expected JSON string".into());
        }
        let mut out = String::new();
        loop {
            let ch = self.bump().ok_or_else(|| "unterminated JSON string".to_string())?;
            match ch {
                '"' => break,
                '\\' => {
                    let esc = self.bump().ok_or_else(|| "unterminated JSON escape".to_string())?;
                    match esc {
                        '"' => out.push('"'),
                        '\\' => out.push('\\'),
                        '/' => out.push('/'),
                        'b' => out.push('\u{08}'),
                        'f' => out.push('\u{0c}'),
                        'n' => out.push('\n'),
                        'r' => out.push('\r'),
                        't' => out.push('\t'),
                        'u' => {
                            let mut code = 0u32;
                            for _ in 0..4 {
                                let h = self.bump().ok_or_else(|| "bad unicode escape".to_string())?;
                                code = code * 16 + h.to_digit(16).ok_or_else(|| "bad unicode escape".to_string())?;
                            }
                            if (0xD800..=0xDBFF).contains(&code) {
                                if self.bump() == Some('\\') && self.bump() == Some('u') {
                                    let mut low = 0u32;
                                    for _ in 0..4 {
                                        let h = self.bump().ok_or_else(|| "bad unicode escape".to_string())?;
                                        low = low * 16 + h.to_digit(16).ok_or_else(|| "bad unicode escape".to_string())?;
                                    }
                                    if (0xDC00..=0xDFFF).contains(&low) {
                                        code = 0x10000 + ((code - 0xD800) << 10) + (low - 0xDC00);
                                    }
                                }
                            }
                            out.push(char::from_u32(code).unwrap_or('\u{fffd}'));
                        }
                        other => return Err(format!("unknown JSON escape \\{}", other)),
                    }
                }
                c => out.push(c),
            }
        }
        Ok(out)
    }
    fn number(&mut self) -> Result<Json, String> {
        let start = self.i;
        if self.peek() == Some('-') { self.i += 1; }
        while let Some(c) = self.peek() {
            if c.is_ascii_digit() || c == '.' || c == 'e' || c == 'E' || c == '+' || c == '-' {
                self.i += 1;
            } else {
                break;
            }
        }
        let raw: String = self.c[start..self.i].iter().collect();
        raw.parse::<f64>().map(Json::Num).map_err(|_| format!("invalid JSON number '{}'", raw))
    }
    fn array(&mut self) -> Result<Json, String> {
        self.bump();
        let mut items = vec![];
        self.ws();
        if self.peek() == Some(']') { self.i += 1; return Ok(Json::Arr(items)); }
        loop {
            items.push(self.value()?);
            self.ws();
            match self.bump() {
                Some(',') => { self.ws(); continue; }
                Some(']') => break,
                _ => return Err("expected ',' or ']' in JSON array".into()),
            }
        }
        Ok(Json::Arr(items))
    }
    fn object(&mut self) -> Result<Json, String> {
        self.bump();
        let mut items = vec![];
        self.ws();
        if self.peek() == Some('}') { self.i += 1; return Ok(Json::Obj(items)); }
        loop {
            self.ws();
            let key = self.string()?;
            self.ws();
            if self.bump() != Some(':') {
                return Err("expected ':' in JSON object".into());
            }
            let val = self.value()?;
            items.push((key, val));
            self.ws();
            match self.bump() {
                Some(',') => { self.ws(); continue; }
                Some('}') => break,
                _ => return Err("expected ',' or '}' in JSON object".into()),
            }
        }
        Ok(Json::Obj(items))
    }
}
