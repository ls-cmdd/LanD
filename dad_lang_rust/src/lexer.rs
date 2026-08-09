// المحلل اللغوي (Lexer) للغة "ضاد" — يحوّل النص المصدري إلى قائمة Tokens.

#[derive(Debug, Clone, PartialEq)]
pub enum TokenKind {
    Number(f64),
    Str(String),
    Ident(String),

    // كلمات مفتاحية
    Def,
    Return,
    If,
    Elif,
    Else,
    While,
    For,
    In,
    Break,
    Continue,
    Class,
    Try,
    Except,
    Finally,
    Raise,
    As,
    Lambda,
    TrueLit,
    FalseLit,
    NoneLit,
    And,
    Or,
    Not,

    // عوامل ورموز
    Plus,
    Minus,
    Star,
    Slash,
    FloorDiv,
    Percent,
    Pow,
    Assign,
    PlusAssign,
    MinusAssign,
    StarAssign,
    SlashAssign,
    EqEq,
    NotEq,
    Lt,
    Gt,
    Le,
    Ge,
    LParen,
    RParen,
    LBracket,
    RBracket,
    LBrace,
    RBrace,
    Comma,
    Colon,
    Dot,
    Arrow,
    Semicolon,

    Newline,
    Indent,
    Dedent,
    Eof,
}

#[derive(Debug, Clone)]
pub struct Token {
    pub kind: TokenKind,
    pub line: usize,
}

#[derive(Debug)]
pub struct LexError {
    pub message: String,
    pub line: usize,
}

impl std::fmt::Display for LexError {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        write!(f, "خطأ لغوي في السطر {}: {}", self.line, self.message)
    }
}

fn digit_value(c: char) -> Option<u32> {
    match c {
        '0'..='9' => c.to_digit(10),
        '٠' => Some(0),
        '١' => Some(1),
        '٢' => Some(2),
        '٣' => Some(3),
        '٤' => Some(4),
        '٥' => Some(5),
        '٦' => Some(6),
        '٧' => Some(7),
        '٨' => Some(8),
        '٩' => Some(9),
        _ => None,
    }
}

fn is_digit_char(c: char) -> bool {
    digit_value(c).is_some()
}

/// علامات التشكيل العربية (الفتحة، الضمة، الكسرة، السكون، الشدة، التنوين ...)
/// تُقبل ضمن المعرِّفات لأن بعض الكلمات المفتاحية تحتوي عليها (مثل "أخيرًا").
fn is_arabic_diacritic(c: char) -> bool {
    matches!(c,
        '\u{0610}'..='\u{061A}'
        | '\u{064B}'..='\u{065F}'
        | '\u{0670}'
        | '\u{06D6}'..='\u{06DC}'
        | '\u{06DF}'..='\u{06E8}'
        | '\u{06EA}'..='\u{06ED}'
    )
}

fn is_ident_start(c: char) -> bool {
    c.is_alphabetic() || c == '_'
}

fn is_ident_continue(c: char) -> bool {
    c.is_alphanumeric() || c == '_' || is_arabic_diacritic(c)
}

fn keyword_lookup(word: &str) -> Option<TokenKind> {
    match word {
        "دالة" => Some(TokenKind::Def),
        "أرجع" => Some(TokenKind::Return),
        "إذا" => Some(TokenKind::If),
        "وإلا_إذا" => Some(TokenKind::Elif),
        "وإلا" => Some(TokenKind::Else),
        "طالما" => Some(TokenKind::While),
        "لكل" => Some(TokenKind::For),
        "في" => Some(TokenKind::In),
        "توقف" => Some(TokenKind::Break),
        "استمر" => Some(TokenKind::Continue),
        "صنف" => Some(TokenKind::Class),
        "حاول" => Some(TokenKind::Try),
        "عدا" => Some(TokenKind::Except),
        "أخيرًا" | "أخيرا" => Some(TokenKind::Finally),
        "ارفع" => Some(TokenKind::Raise),
        "صحيح" => Some(TokenKind::TrueLit),
        "خطأ" => Some(TokenKind::FalseLit),
        "عدم" => Some(TokenKind::NoneLit),
        "و" => Some(TokenKind::And),
        "أو" => Some(TokenKind::Or),
        "ليس" => Some(TokenKind::Not),
        "كـ" | "كَ" => Some(TokenKind::As),
        "لامدا" => Some(TokenKind::Lambda),
        _ => None,
    }
}

pub fn tokenize(source: &str) -> Result<Vec<Token>, LexError> {
    let chars: Vec<char> = source.chars().collect();
    let n = chars.len();
    let mut i: usize = 0;
    let mut line: usize = 1;
    let mut tokens: Vec<Token> = Vec::new();
    let mut indent_stack: Vec<usize> = vec![0];
    let mut at_line_start = true;
    let mut paren_depth: i32 = 0;

    while i < n {
        if at_line_start && paren_depth == 0 {
            let mut indent = 0usize;
            while i < n && (chars[i] == ' ' || chars[i] == '\t') {
                indent += if chars[i] == ' ' { 1 } else { 8 };
                i += 1;
            }
            // سطر فارغ: تجاهل بلا حساب إزاحة
            if i < n && (chars[i] == '\n' || chars[i] == '\r') {
                if chars[i] == '\r' && i + 1 < n && chars[i + 1] == '\n' {
                    i += 1;
                }
                i += 1;
                line += 1;
                continue;
            }
            // سطر تعليق بالكامل: تجاهل
            if i < n && chars[i] == '#' {
                while i < n && chars[i] != '\n' && chars[i] != '\r' {
                    i += 1;
                }
                continue;
            }
            if i >= n {
                break;
            }
            let top = *indent_stack.last().unwrap();
            if indent > top {
                indent_stack.push(indent);
                tokens.push(Token { kind: TokenKind::Indent, line });
            }
            while indent < *indent_stack.last().unwrap() {
                indent_stack.pop();
                tokens.push(Token { kind: TokenKind::Dedent, line });
            }
            if indent != *indent_stack.last().unwrap() {
                return Err(LexError {
                    message: "مسافة بادئة غير متطابقة (indentation error)".to_string(),
                    line,
                });
            }
            at_line_start = false;
            continue;
        }

        let ch = chars[i];

        if ch == ' ' || ch == '\t' {
            i += 1;
            continue;
        }

        if ch == '#' {
            while i < n && chars[i] != '\n' && chars[i] != '\r' {
                i += 1;
            }
            continue;
        }

        if ch == '\n' || ch == '\r' {
            if ch == '\r' && i + 1 < n && chars[i + 1] == '\n' {
                i += 1;
            }
            i += 1;
            line += 1;
            if paren_depth == 0 {
                tokens.push(Token { kind: TokenKind::Newline, line: line - 1 });
                at_line_start = true;
            }
            continue;
        }

        // نص ثلاثي الاقتباس: يُتجاهل بالكامل (يُستخدم كتعليق موثَّق فقط)
        if ch == '"' && i + 2 < n && chars[i + 1] == '"' && chars[i + 2] == '"' {
            let mut j = i + 3;
            let mut closed = false;
            while j + 2 < n {
                if chars[j] == '"' && chars[j + 1] == '"' && chars[j + 2] == '"' {
                    closed = true;
                    break;
                }
                if chars[j] == '\n' {
                    line += 1;
                }
                j += 1;
            }
            if !closed {
                return Err(LexError { message: "نص ثلاثي غير مغلق".to_string(), line });
            }
            i = j + 3;
            continue;
        }

        // نصوص عادية
        if ch == '"' || ch == '\'' {
            let quote = ch;
            let mut j = i + 1;
            let mut buf = String::new();
            while j < n && chars[j] != quote {
                if chars[j] == '\\' && j + 1 < n {
                    let esc = chars[j + 1];
                    let real = match esc {
                        'n' => '\n',
                        't' => '\t',
                        '"' => '"',
                        '\'' => '\'',
                        '\\' => '\\',
                        other => other,
                    };
                    buf.push(real);
                    j += 2;
                } else {
                    if chars[j] == '\n' {
                        line += 1;
                    }
                    buf.push(chars[j]);
                    j += 1;
                }
            }
            if j >= n {
                return Err(LexError { message: "نص غير مغلق (missing closing quote)".to_string(), line });
            }
            tokens.push(Token { kind: TokenKind::Str(buf), line });
            i = j + 1;
            continue;
        }

        // الأرقام
        if is_digit_char(ch) {
            let mut j = i;
            let mut text = String::new();
            let mut has_dot = false;
            while j < n && (is_digit_char(chars[j]) || (chars[j] == '.' && !has_dot)) {
                if chars[j] == '.' {
                    has_dot = true;
                    text.push('.');
                } else {
                    let d = digit_value(chars[j]).unwrap();
                    text.push(std::char::from_digit(d, 10).unwrap());
                }
                j += 1;
            }
            let value: f64 = text.parse().map_err(|_| LexError {
                message: format!("رقم غير صالح: {}", text),
                line,
            })?;
            tokens.push(Token { kind: TokenKind::Number(value), line });
            i = j;
            continue;
        }

        // المعرِّفات والكلمات المفتاحية
        if is_ident_start(ch) {
            let mut j = i;
            while j < n && is_ident_continue(chars[j]) {
                j += 1;
            }
            let word: String = chars[i..j].iter().collect();
            match keyword_lookup(&word) {
                Some(kind) => tokens.push(Token { kind, line }),
                None => tokens.push(Token { kind: TokenKind::Ident(word), line }),
            }
            i = j;
            continue;
        }

        // العوامل والرموز (من الأطول إلى الأقصر)
        if i + 1 < n {
            let two: String = chars[i..i + 2].iter().collect();
            let two_char_kind = match two.as_str() {
                "==" => Some(TokenKind::EqEq),
                "!=" => Some(TokenKind::NotEq),
                "<=" => Some(TokenKind::Le),
                ">=" => Some(TokenKind::Ge),
                "->" => Some(TokenKind::Arrow),
                "//" => Some(TokenKind::FloorDiv),
                "**" => Some(TokenKind::Pow),
                "+=" => Some(TokenKind::PlusAssign),
                "-=" => Some(TokenKind::MinusAssign),
                "*=" => Some(TokenKind::StarAssign),
                "/=" => Some(TokenKind::SlashAssign),
                _ => None,
            };
            if let Some(kind) = two_char_kind {
                tokens.push(Token { kind, line });
                i += 2;
                continue;
            }
        }

        let single = match ch {
            '+' => Some(TokenKind::Plus),
            '-' => Some(TokenKind::Minus),
            '*' => Some(TokenKind::Star),
            '/' => Some(TokenKind::Slash),
            '%' => Some(TokenKind::Percent),
            '=' => Some(TokenKind::Assign),
            '<' => Some(TokenKind::Lt),
            '>' => Some(TokenKind::Gt),
            '(' => Some(TokenKind::LParen),
            ')' => Some(TokenKind::RParen),
            '[' => Some(TokenKind::LBracket),
            ']' => Some(TokenKind::RBracket),
            '{' => Some(TokenKind::LBrace),
            '}' => Some(TokenKind::RBrace),
            ',' => Some(TokenKind::Comma),
            ':' => Some(TokenKind::Colon),
            '.' => Some(TokenKind::Dot),
            ';' => Some(TokenKind::Semicolon),
            _ => None,
        };

        if let Some(kind) = single {
            match ch {
                '(' | '[' | '{' => paren_depth += 1,
                ')' | ']' | '}' => paren_depth = (paren_depth - 1).max(0),
                _ => {}
            }
            tokens.push(Token { kind, line });
            i += 1;
            continue;
        }

        return Err(LexError { message: format!("رمز غير معروف: '{}'", ch), line });
    }

    if let Some(last) = tokens.last() {
        if last.kind != TokenKind::Newline {
            tokens.push(Token { kind: TokenKind::Newline, line });
        }
    }
    while indent_stack.len() > 1 {
        indent_stack.pop();
        tokens.push(Token { kind: TokenKind::Dedent, line });
    }
    tokens.push(Token { kind: TokenKind::Eof, line });
    Ok(tokens)
}
