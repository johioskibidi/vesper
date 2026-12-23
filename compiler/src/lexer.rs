//! Vesper lexer. Produces a flat token stream with source locations.

#[derive(Debug, Clone, PartialEq)]
pub enum TokKind {
    Int(i64),
    Float(f64),
    Str(String),
    Ident(String),
    Fn, Let, Var, Const, Struct, Class, Interface, Implements, Extends, If, Else, While, For,
    In, Return, Break, Continue, True, False, Null, Async, Await, Unsafe, Pub, Import, As, New,
    SelfKw, Super, Loop, Match, Enum, Extern, Static, Try, Catch, Throw, Defer,
    Plus, Minus, Star, Slash, Percent, Power,
    Eq, EqEq, BangEq, Lt, Gt, LtEq, GtEq, AndAnd, OrOr, Bang, Amp, Pipe, Caret, Tilde, Shl, Shr,
    PlusEq, MinusEq, StarEq, SlashEq, PercentEq, PlusPlus, MinusMinus,
    Arrow, FatArrow, Question, Colon, DoubleColon, Semi, Comma, Dot, DotDot, DotDotEq,
    LParen, RParen, LBrace, RBrace, LBracket, RBracket, Newline, Eof,
}

#[derive(Debug, Clone)]
pub struct Token {
    pub kind: TokKind,
    pub line: usize,
    pub col: usize,
}

#[derive(Debug, Clone)]
pub struct LexError {
    pub line: usize,
    pub col: usize,
    pub message: String,
}

pub fn lex(source: &str) -> Result<Vec<Token>, LexError> {
    let chars: Vec<char> = source.chars().collect();
    let mut i = 0usize;
    let mut line = 1usize;
    let mut col = 1usize;
    let mut out: Vec<Token> = Vec::new();

    let err = |line: usize, col: usize, msg: &str| LexError {
        line,
        col,
        message: msg.to_string(),
    };

    while i < chars.len() {
        let c = chars[i];
        if c == ' ' || c == '\t' || c == '\r' {
            i += 1;
            col += 1;
            continue;
        }
        if c == '\n' {
            out.push(Token { kind: TokKind::Newline, line, col });
            i += 1;
            line += 1;
            col = 1;
            continue;
        }
        if c == '/' && i + 1 < chars.len() && chars[i + 1] == '/' {
            while i < chars.len() && chars[i] != '\n' {
                i += 1;
                col += 1;
            }
            continue;
        }
        if c == '/' && i + 1 < chars.len() && chars[i + 1] == '*' {
            let (sl, sc) = (line, col);
            i += 2;
            col += 2;
            let mut closed = false;
            while i + 1 < chars.len() {
                if chars[i] == '*' && chars[i + 1] == '/' {
                    i += 2;
                    col += 2;
                    closed = true;
                    break;
                }
                if chars[i] == '\n' {
                    line += 1;
                    col = 1;
                } else {
                    col += 1;
                }
                i += 1;
            }
            if !closed {
                return Err(err(sl, sc, "unterminated block comment"));
            }
            continue;
        }

        let (sl, sc) = (line, col);
        let start = i;

        // Numbers
        if c.is_ascii_digit() {
            let mut is_float = false;
            if c == '0' && i + 1 < chars.len() && (chars[i + 1] == 'x' || chars[i + 1] == 'X') {
                i += 2;
                while i < chars.len() && (chars[i].is_ascii_hexdigit() || chars[i] == '_') {
                    i += 1;
                }
                let raw: String = chars[start + 2..i].iter().filter(|c| **c != '_').collect();
                let v = i64::from_str_radix(&raw, 16)
                    .map_err(|_| err(sl, sc, "invalid hexadecimal number"))?;
                col += i - start;
                out.push(Token { kind: TokKind::Int(v), line: sl, col: sc });
                continue;
            }
            if c == '0' && i + 1 < chars.len() && (chars[i + 1] == 'b' || chars[i + 1] == 'B') {
                i += 2;
                let bs = i;
                while i < chars.len() && (chars[i] == '0' || chars[i] == '1' || chars[i] == '_') {
                    i += 1;
                }
                let raw: String = chars[bs..i].iter().filter(|c| **c != '_').collect();
                let v = i64::from_str_radix(&raw, 2)
                    .map_err(|_| err(sl, sc, "invalid binary number"))?;
                col += i - start;
                out.push(Token { kind: TokKind::Int(v), line: sl, col: sc });
                continue;
            }
            while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '_') {
                i += 1;
            }
            if i < chars.len() && chars[i] == '.' && i + 1 < chars.len() && chars[i + 1].is_ascii_digit() {
                is_float = true;
                i += 1;
                while i < chars.len() && (chars[i].is_ascii_digit() || chars[i] == '_') {
                    i += 1;
                }
            }
            if i < chars.len() && (chars[i] == 'e' || chars[i] == 'E') {
                is_float = true;
                i += 1;
                if i < chars.len() && (chars[i] == '+' || chars[i] == '-') {
                    i += 1;
                }
                while i < chars.len() && chars[i].is_ascii_digit() {
                    i += 1;
                }
            }
            let raw: String = chars[start..i].iter().filter(|c| **c != '_').collect();
            col += i - start;
            if is_float {
                let v: f64 = raw.parse().map_err(|_| err(sl, sc, "invalid float literal"))?;
                out.push(Token { kind: TokKind::Float(v), line: sl, col: sc });
            } else {
                let v: i64 = raw.parse().map_err(|_| err(sl, sc, "integer literal is too large"))?;
                out.push(Token { kind: TokKind::Int(v), line: sl, col: sc });
            }
            continue;
        }

        // Strings
        if c == '"' || c == '\'' {
            let quote = c;
            i += 1;
            col += 1;
            let mut s = String::new();
            let mut closed = false;
            while i < chars.len() {
                let ch = chars[i];
                if ch == quote {
                    i += 1;
                    col += 1;
                    closed = true;
                    break;
                }
                if ch == '\n' {
                    break;
                }
                if ch == '\\' {
                    i += 1;
                    col += 1;
                    if i >= chars.len() {
                        break;
                    }
                    let e = chars[i];
                    let repl = match e {
                        'n' => '\n',
                        't' => '\t',
                        'r' => '\r',
                        '0' => '\0',
                        '\\' => '\\',
                        '"' => '"',
                        '\'' => '\'',
                        'e' => '\x1b',
                        'x' => {
                            if i + 2 < chars.len() {
                                let h: String = chars[i + 1..i + 3].iter().collect();
                                if let Ok(v) = u8::from_str_radix(&h, 16) {
                                    i += 2;
                                    col += 2;
                                    s.push(v as char);
                                    i += 1;
                                    col += 1;
                                    continue;
                                }
                            }
                            'x'
                        }
                        other => other,
                    };
                    s.push(repl);
                    i += 1;
                    col += 1;
                    continue;
                }
                s.push(ch);
                i += 1;
                col += 1;
            }
            if !closed {
                return Err(err(sl, sc, "unterminated string literal"));
            }
            out.push(Token { kind: TokKind::Str(s), line: sl, col: sc });
            continue;
        }

        // Identifiers / keywords
        if c.is_alphabetic() || c == '_' {
            while i < chars.len() && (chars[i].is_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            col += i - start;
            let kind = match word.as_str() {
                "fn" => TokKind::Fn,
                "let" => TokKind::Let,
                "var" => TokKind::Var,
                "const" => TokKind::Const,
                "struct" => TokKind::Struct,
                "class" => TokKind::Class,
                "interface" => TokKind::Interface,
                "implements" => TokKind::Implements,
                "extends" => TokKind::Extends,
                "if" => TokKind::If,
                "else" => TokKind::Else,
                "while" => TokKind::While,
                "for" => TokKind::For,
                "in" => TokKind::In,
                "return" => TokKind::Return,
                "break" => TokKind::Break,
                "continue" => TokKind::Continue,
                "true" => TokKind::True,
                "false" => TokKind::False,
                "null" => TokKind::Null,
                "async" => TokKind::Async,
                "await" => TokKind::Await,
                "unsafe" => TokKind::Unsafe,
                "pub" => TokKind::Pub,
                "import" | "use" => TokKind::Import,
                "as" => TokKind::As,
                "new" => TokKind::New,
                "self" | "this" => TokKind::SelfKw,
                "super" => TokKind::Super,
                "loop" => TokKind::Loop,
                "match" => TokKind::Match,
                "enum" => TokKind::Enum,
                "extern" => TokKind::Extern,
                "static" => TokKind::Static,
                "try" => TokKind::Try,
                "catch" => TokKind::Catch,
                "throw" => TokKind::Throw,
                "defer" => TokKind::Defer,
                _ => TokKind::Ident(word),
            };
            out.push(Token { kind, line: sl, col: sc });
            continue;
        }

        // Operators / punctuation
        let next = if i + 1 < chars.len() { Some(chars[i + 1]) } else { None };
        let next2 = if i + 2 < chars.len() { Some(chars[i + 2]) } else { None };
        let (kind, len) = match (c, next, next2) {
            ('*', Some('*'), _) => (TokKind::Power, 2),
            ('<', Some('<'), Some('=')) => (TokKind::Shl, 2), // handled below as << then =
            ('>', Some('>'), Some('=')) => (TokKind::Shr, 2),
            ('<', Some('<'), _) => (TokKind::Shl, 2),
            ('>', Some('>'), _) => (TokKind::Shr, 2),
            ('=', Some('='), _) => (TokKind::EqEq, 2),
            ('!', Some('='), _) => (TokKind::BangEq, 2),
            ('<', Some('='), _) => (TokKind::LtEq, 2),
            ('>', Some('='), _) => (TokKind::GtEq, 2),
            ('&', Some('&'), _) => (TokKind::AndAnd, 2),
            ('|', Some('|'), _) => (TokKind::OrOr, 2),
            ('+', Some('='), _) => (TokKind::PlusEq, 2),
            ('-', Some('='), _) => (TokKind::MinusEq, 2),
            ('*', Some('='), _) => (TokKind::StarEq, 2),
            ('/', Some('='), _) => (TokKind::SlashEq, 2),
            ('%', Some('='), _) => (TokKind::PercentEq, 2),
            ('+', Some('+'), _) => (TokKind::PlusPlus, 2),
            ('-', Some('-'), _) => (TokKind::MinusMinus, 2),
            ('-', Some('>'), _) => (TokKind::Arrow, 2),
            ('=', Some('>'), _) => (TokKind::FatArrow, 2),
            ('.', Some('.'), Some('=')) => (TokKind::DotDotEq, 3),
            ('.', Some('.'), _) => (TokKind::DotDot, 2),
            (':', Some(':'), _) => (TokKind::DoubleColon, 2),
            ('=', _, _) => (TokKind::Eq, 1),
            ('<', _, _) => (TokKind::Lt, 1),
            ('>', _, _) => (TokKind::Gt, 1),
            ('+', _, _) => (TokKind::Plus, 1),
            ('-', _, _) => (TokKind::Minus, 1),
            ('*', _, _) => (TokKind::Star, 1),
            ('/', _, _) => (TokKind::Slash, 1),
            ('%', _, _) => (TokKind::Percent, 1),
            ('!', _, _) => (TokKind::Bang, 1),
            ('&', _, _) => (TokKind::Amp, 1),
            ('|', _, _) => (TokKind::Pipe, 1),
            ('^', _, _) => (TokKind::Caret, 1),
            ('~', _, _) => (TokKind::Tilde, 1),
            ('?', _, _) => (TokKind::Question, 1),
            (':', _, _) => (TokKind::Colon, 1),
            (';', _, _) => (TokKind::Semi, 1),
            (',', _, _) => (TokKind::Comma, 1),
            ('.', _, _) => (TokKind::Dot, 1),
            ('(', _, _) => (TokKind::LParen, 1),
            (')', _, _) => (TokKind::RParen, 1),
            ('{', _, _) => (TokKind::LBrace, 1),
            ('}', _, _) => (TokKind::RBrace, 1),
            ('[', _, _) => (TokKind::LBracket, 1),
            (']', _, _) => (TokKind::RBracket, 1),
            _ => return Err(err(sl, sc, &format!("unexpected character '{}'", c))),
        };
        i += len;
        col += len;
        out.push(Token { kind, line: sl, col: sc });
    }

    out.push(Token { kind: TokKind::Eof, line, col });
    Ok(out)
}
