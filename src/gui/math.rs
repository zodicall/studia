use gpui_kit::component::{ActiveTheme as _, StyledExt as _, h_flex, v_flex};
use gpui_kit::{
    AnyElement, App, Hsla, IntoElement, ParentElement as _, Pixels, Styled as _, div,
    prelude::FluentBuilder as _, px,
};

/// Normalizes LaTeX math delimiters (`\(...\)` -> `$...$`, `\[...\]` -> `$$...$$`)
/// while leaving fenced code blocks and inline code spans untouched.
pub fn preprocess_math_delimiters(source: &str) -> String {
    if !source.contains("\\(") && !source.contains("\\[") {
        return source.to_string();
    }

    let mut out = String::with_capacity(source.len() + 16);
    let bytes = source.as_bytes();
    let len = bytes.len();
    let mut i = 0;
    let mut at_line_start = true;
    let mut in_fence: Option<(u8, usize)> = None;
    let mut inline_code_ticks: usize = 0;

    while i < len {
        // Track fenced code blocks (``` or ~~~) at line starts.
        if at_line_start && inline_code_ticks == 0 {
            let mut j = i;
            let mut spaces = 0;
            while j < len && bytes[j] == b' ' && spaces < 3 {
                j += 1;
                spaces += 1;
            }
            if j < len && (bytes[j] == b'`' || bytes[j] == b'~') {
                let marker = bytes[j];
                let mut k = j;
                while k < len && bytes[k] == marker {
                    k += 1;
                }
                let run = k - j;
                if run >= 3 {
                    let line_end = source[i..].find('\n').map_or(len, |off| i + off + 1);
                    if let Some((f_char, f_len)) = in_fence {
                        if marker == f_char && run >= f_len && source[k..line_end].trim().is_empty()
                        {
                            in_fence = None;
                        }
                    } else {
                        in_fence = Some((marker, run));
                    }
                    out.push_str(&source[i..line_end]);
                    i = line_end;
                    at_line_start = true;
                    continue;
                }
            }
        }

        if in_fence.is_some() {
            let line_end = source[i..].find('\n').map_or(len, |off| i + off + 1);
            out.push_str(&source[i..line_end]);
            i = line_end;
            at_line_start = true;
            continue;
        }

        // Track inline code spans (`...`, ``...``, etc.).
        if bytes[i] == b'`' {
            let start = i;
            while i < len && bytes[i] == b'`' {
                i += 1;
            }
            let run = i - start;
            if inline_code_ticks == 0 {
                inline_code_ticks = run;
            } else if inline_code_ticks == run {
                inline_code_ticks = 0;
            }
            out.push_str(&source[start..i]);
            at_line_start = false;
            continue;
        }

        if inline_code_ticks == 0 && bytes[i] == b'\\' && i + 1 < len {
            if bytes[i + 1] == b'[' {
                if let Some(close_rel) = find_closing_delimiter(&source[i + 2..], "\\]") {
                    let inner = source[i + 2..i + 2 + close_rel].trim();
                    if !out.ends_with('\n') && !out.is_empty() {
                        out.push('\n');
                    }
                    if !out.ends_with("\n\n") && !out.is_empty() {
                        out.push('\n');
                    }
                    out.push_str("$$\n");
                    out.push_str(inner);
                    out.push_str("\n$$\n\n");
                    i = i + 2 + close_rel + 2;
                    at_line_start = true;
                    continue;
                }
            } else if bytes[i + 1] == b'('
                && let Some(close_rel) = find_closing_delimiter(&source[i + 2..], "\\)")
            {
                let inner = source[i + 2..i + 2 + close_rel].trim();
                if !inner.is_empty() && !inner.contains('\n') {
                    out.push('$');
                    out.push_str(inner);
                    out.push('$');
                    i = i + 2 + close_rel + 2;
                    at_line_start = false;
                    continue;
                }
            }
        }

        let ch = source[i..].chars().next().unwrap();
        out.push(ch);
        at_line_start = ch == '\n';
        i += ch.len_utf8();
    }

    out
}

fn find_closing_delimiter(rest: &str, close: &str) -> Option<usize> {
    let mut search_from = 0;
    while let Some(pos) = rest[search_from..].find(close) {
        let abs = search_from + pos;
        // Ensure the leading backslash of `close` is not itself escaped (`\\)`).
        let backslashes = rest[..abs]
            .bytes()
            .rev()
            .take_while(|&b| b == b'\\')
            .count();
        if backslashes % 2 == 0 {
            return Some(abs);
        }
        search_from = abs + 1;
    }
    None
}

/// Guards against accidental prose spans between two currency `$` signs (e.g. "$5 and $10").
pub fn looks_like_math(raw: &str) -> bool {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return false;
    }
    if trimmed.contains('\\')
        || trimmed.contains('_')
        || trimmed.contains('^')
        || trimmed.contains('=')
        || trimmed.contains('<')
        || trimmed.contains('>')
        || trimmed.contains('+')
        || trimmed.contains('*')
        || trimmed.contains('/')
        || trimmed.contains('{')
        || trimmed.contains('}')
        || trimmed.contains('(')
        || trimmed.contains(')')
        || trimmed.contains('[')
        || trimmed.contains(']')
        || trimmed.contains('|')
    {
        return true;
    }
    // Single token (like `T`, `P`, `v`, `h`, `x`, `m`, `S`, `180`, `-x`) is always math.
    let words: Vec<&str> = trimmed.split_whitespace().collect();
    if words.len() == 1 {
        return true;
    }
    // If it starts with digits followed by lowercase prose words (e.g. "5 and ", "10 or "),
    // treat it as currency prose rather than math.
    let starts_with_num = words.first().is_some_and(|w| {
        w.chars()
            .all(|c| c.is_ascii_digit() || c == '.' || c == ',')
    });
    let has_prose_word = words
        .iter()
        .skip(1)
        .any(|w| w.len() >= 2 && w.chars().all(|c| c.is_alphabetic()));
    !(starts_with_num && has_prose_word)
}

#[derive(Debug, Clone, PartialEq)]
pub enum AccentKind {
    Dot,
    DDot,
    Bar,
    Vec,
    Hat,
    Tilde,
    Overline,
}

#[derive(Debug, Clone, PartialEq)]
pub enum MathNode {
    Var(String),
    Number(String),
    Symbol(String),
    Op {
        text: String,
        spaced: bool,
    },
    Text {
        content: String,
        bold: bool,
    },
    Space(f32),
    Script {
        base: Box<MathNode>,
        sub: Option<Vec<MathNode>>,
        sup: Option<Vec<MathNode>>,
    },
    Frac {
        num: Vec<MathNode>,
        den: Vec<MathNode>,
    },
    Sqrt {
        index: Option<Vec<MathNode>>,
        radicand: Vec<MathNode>,
    },
    Accent {
        kind: AccentKind,
        body: Vec<MathNode>,
    },
    Delim {
        open: String,
        close: String,
        body: Vec<MathNode>,
    },
    Group(Vec<MathNode>),
}

#[derive(Debug, Clone, PartialEq)]
enum Token {
    Command(String),
    LBrace,
    RBrace,
    LBracket,
    RBracket,
    Sub,
    Sup,
    Space,
    Char(char),
}

fn tokenize(input: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    let chars: Vec<char> = input.chars().collect();
    let mut i = 0;

    while i < chars.len() {
        let ch = chars[i];
        match ch {
            '\\' => {
                i += 1;
                if i >= chars.len() {
                    break;
                }
                let next = chars[i];
                if next.is_ascii_alphabetic() {
                    let start = i;
                    while i < chars.len() && chars[i].is_ascii_alphabetic() {
                        i += 1;
                    }
                    let cmd: String = chars[start..i].iter().collect();
                    tokens.push(Token::Command(cmd));
                } else {
                    tokens.push(Token::Command(next.to_string()));
                    i += 1;
                }
            }
            '{' => {
                tokens.push(Token::LBrace);
                i += 1;
            }
            '}' => {
                tokens.push(Token::RBrace);
                i += 1;
            }
            '[' => {
                tokens.push(Token::LBracket);
                i += 1;
            }
            ']' => {
                tokens.push(Token::RBracket);
                i += 1;
            }
            '_' => {
                tokens.push(Token::Sub);
                i += 1;
            }
            '^' => {
                tokens.push(Token::Sup);
                i += 1;
            }
            c if c.is_whitespace() => {
                while i < chars.len() && chars[i].is_whitespace() {
                    i += 1;
                }
                tokens.push(Token::Space);
            }
            other => {
                tokens.push(Token::Char(other));
                i += 1;
            }
        }
    }

    tokens
}

struct Parser<'a> {
    tokens: &'a [Token],
    pos: usize,
}

impl<'a> Parser<'a> {
    fn new(tokens: &'a [Token]) -> Self {
        Self { tokens, pos: 0 }
    }

    fn peek(&self) -> Option<&Token> {
        self.tokens.get(self.pos)
    }

    fn next(&mut self) -> Option<&Token> {
        let tok = self.tokens.get(self.pos);
        if tok.is_some() {
            self.pos += 1;
        }
        tok
    }

    fn skip_spaces(&mut self) {
        while matches!(self.peek(), Some(Token::Space)) {
            self.pos += 1;
        }
    }

    fn parse_seq(&mut self, stop_on_rbrace: bool, stop_on_right: bool) -> Vec<MathNode> {
        let mut nodes = Vec::new();
        while let Some(tok) = self.peek() {
            match tok {
                Token::RBrace if stop_on_rbrace => {
                    self.pos += 1;
                    break;
                }
                Token::Command(cmd) if stop_on_right && cmd == "right" => {
                    break;
                }
                Token::Space => {
                    self.pos += 1;
                }
                _ => {
                    if let Some(node) = self.parse_item(&nodes) {
                        nodes.push(node);
                    }
                }
            }
        }
        nodes
    }

    fn parse_item(&mut self, prev_nodes: &[MathNode]) -> Option<MathNode> {
        let mut atom = self.parse_atom(prev_nodes)?;
        let mut sub: Option<Vec<MathNode>> = None;
        let mut sup: Option<Vec<MathNode>> = None;

        loop {
            let saved = self.pos;
            self.skip_spaces();
            match self.peek() {
                Some(Token::Sub) => {
                    self.pos += 1;
                    sub = Some(self.parse_script_arg());
                }
                Some(Token::Sup) => {
                    self.pos += 1;
                    sup = Some(self.parse_script_arg());
                }
                _ => {
                    self.pos = saved;
                    break;
                }
            }
        }

        if sub.is_some() || sup.is_some() {
            atom = MathNode::Script {
                base: Box::new(atom),
                sub,
                sup,
            };
        }
        Some(atom)
    }

    fn parse_script_arg(&mut self) -> Vec<MathNode> {
        self.skip_spaces();
        match self.peek() {
            Some(Token::LBrace) => {
                self.pos += 1;
                self.parse_seq(true, false)
            }
            Some(_) => self.parse_atom(&[]).into_iter().collect(),
            None => Vec::new(),
        }
    }

    fn parse_group_or_atom(&mut self) -> Vec<MathNode> {
        self.skip_spaces();
        match self.peek() {
            Some(Token::LBrace) => {
                self.pos += 1;
                self.parse_seq(true, false)
            }
            Some(_) => self.parse_atom(&[]).into_iter().collect(),
            None => Vec::new(),
        }
    }

    fn parse_raw_text_arg(&mut self) -> String {
        self.skip_spaces();
        let mut out = String::new();
        if matches!(self.peek(), Some(Token::LBrace)) {
            self.pos += 1;
            let mut depth = 1usize;
            while let Some(tok) = self.next() {
                match tok {
                    Token::LBrace => {
                        depth += 1;
                        out.push('{');
                    }
                    Token::RBrace => {
                        depth -= 1;
                        if depth == 0 {
                            break;
                        }
                        out.push('}');
                    }
                    Token::LBracket => out.push('['),
                    Token::RBracket => out.push(']'),
                    Token::Sub => out.push('_'),
                    Token::Sup => out.push('^'),
                    Token::Space => out.push(' '),
                    Token::Char(c) => out.push(*c),
                    Token::Command(cmd) => {
                        if let Some(sym) = map_latex_symbol(cmd) {
                            out.push_str(sym);
                        } else if cmd == "," || cmd == ";" || cmd == ":" || cmd == " " {
                            out.push(' ');
                        } else {
                            out.push_str(cmd);
                        }
                    }
                }
            }
        } else if let Some(Token::Char(c)) = self.next() {
            out.push(*c);
        }
        out
    }

    fn parse_delim_token(&mut self) -> String {
        self.skip_spaces();
        match self.next() {
            Some(Token::Char('.')) => String::new(),
            Some(Token::Char(c)) => c.to_string(),
            Some(Token::LBracket) => "[".into(),
            Some(Token::RBracket) => "]".into(),
            Some(Token::LBrace) => "{".into(),
            Some(Token::RBrace) => "}".into(),
            Some(Token::Command(cmd)) => match cmd.as_str() {
                "{" => "{".into(),
                "}" => "}".into(),
                "|" | "Vert" => "‖".into(),
                "vert" => "|".into(),
                "langle" => "⟨".into(),
                "rangle" => "⟩".into(),
                "lfloor" => "⌊".into(),
                "rfloor" => "⌋".into(),
                "lceil" => "⌈".into(),
                "rceil" => "⌉".into(),
                "." => String::new(),
                other => other.to_string(),
            },
            _ => String::new(),
        }
    }

    fn parse_atom(&mut self, prev_nodes: &[MathNode]) -> Option<MathNode> {
        self.skip_spaces();
        let tok = self.next()?.clone();
        match tok {
            Token::LBrace => Some(MathNode::Group(self.parse_seq(true, false))),
            Token::RBrace => None,
            Token::LBracket => Some(MathNode::Op {
                text: "[".into(),
                spaced: false,
            }),
            Token::RBracket => Some(MathNode::Op {
                text: "]".into(),
                spaced: false,
            }),
            Token::Sub | Token::Sup => {
                // Orphan subscript/superscript with empty base.
                let arg = self.parse_script_arg();
                let is_sub = matches!(tok, Token::Sub);
                Some(MathNode::Script {
                    base: Box::new(MathNode::Text {
                        content: String::new(),
                        bold: false,
                    }),
                    sub: is_sub.then_some(arg.clone()),
                    sup: (!is_sub).then_some(arg),
                })
            }
            Token::Space => None,
            Token::Char(c) => {
                if c.is_ascii_digit() {
                    let mut num = String::from(c);
                    while let Some(Token::Char(next_c)) = self.peek() {
                        if next_c.is_ascii_digit() || *next_c == '.' {
                            num.push(*next_c);
                            self.pos += 1;
                        } else {
                            break;
                        }
                    }
                    Some(MathNode::Number(num))
                } else if c.is_alphabetic() {
                    Some(MathNode::Var(c.to_string()))
                } else {
                    let (text, spaced) = match c {
                        '=' => ("=".into(), true),
                        '<' => ("<".into(), true),
                        '>' => (">".into(), true),
                        '+' => ("+".into(), !is_unary_position(prev_nodes)),
                        '-' => ("−".into(), !is_unary_position(prev_nodes)),
                        '*' => ("·".into(), true),
                        '/' => ("/".into(), false),
                        ',' => (",".into(), false),
                        ';' => (";".into(), false),
                        ':' => (":".into(), false),
                        '~' => return Some(MathNode::Space(0.25)),
                        other => (other.to_string(), false),
                    };
                    Some(MathNode::Op { text, spaced })
                }
            }
            Token::Command(cmd) => self.parse_command(&cmd, prev_nodes),
        }
    }

    fn parse_command(&mut self, cmd: &str, prev_nodes: &[MathNode]) -> Option<MathNode> {
        match cmd {
            "frac" | "dfrac" | "tfrac" => {
                let num = self.parse_group_or_atom();
                let den = self.parse_group_or_atom();
                Some(MathNode::Frac { num, den })
            }
            "sqrt" => {
                self.skip_spaces();
                let index = if matches!(self.peek(), Some(Token::LBracket)) {
                    self.pos += 1;
                    let mut idx_tokens = Vec::new();
                    while let Some(tok) = self.next() {
                        if matches!(tok, Token::RBracket) {
                            break;
                        }
                        idx_tokens.push(tok.clone());
                    }
                    let mut sub_parser = Parser::new(&idx_tokens);
                    Some(sub_parser.parse_seq(false, false))
                } else {
                    None
                };
                let radicand = self.parse_group_or_atom();
                Some(MathNode::Sqrt { index, radicand })
            }
            "text" | "mathrm" | "textrm" | "operatorname" | "mbox" | "rm" => {
                let content = self.parse_raw_text_arg();
                Some(MathNode::Text {
                    content,
                    bold: false,
                })
            }
            "mathbf" | "textbf" | "boldsymbol" | "bm" => {
                let content = self.parse_raw_text_arg();
                Some(MathNode::Text {
                    content,
                    bold: true,
                })
            }
            "mathit" | "textit" => {
                let content = self.parse_raw_text_arg();
                Some(MathNode::Var(content))
            }
            "dot" => Some(MathNode::Accent {
                kind: AccentKind::Dot,
                body: self.parse_group_or_atom(),
            }),
            "ddot" => Some(MathNode::Accent {
                kind: AccentKind::DDot,
                body: self.parse_group_or_atom(),
            }),
            "bar" => Some(MathNode::Accent {
                kind: AccentKind::Bar,
                body: self.parse_group_or_atom(),
            }),
            "overline" => Some(MathNode::Accent {
                kind: AccentKind::Overline,
                body: self.parse_group_or_atom(),
            }),
            "vec" | "overrightarrow" => Some(MathNode::Accent {
                kind: AccentKind::Vec,
                body: self.parse_group_or_atom(),
            }),
            "hat" | "widehat" => Some(MathNode::Accent {
                kind: AccentKind::Hat,
                body: self.parse_group_or_atom(),
            }),
            "tilde" | "widetilde" => Some(MathNode::Accent {
                kind: AccentKind::Tilde,
                body: self.parse_group_or_atom(),
            }),
            "left" => {
                let open = self.parse_delim_token();
                let body = self.parse_seq(false, true);
                let close = if matches!(self.peek(), Some(Token::Command(c)) if c == "right") {
                    self.pos += 1;
                    self.parse_delim_token()
                } else {
                    String::new()
                };
                Some(MathNode::Delim { open, close, body })
            }
            "right" => {
                let close = self.parse_delim_token();
                (!close.is_empty()).then_some(MathNode::Op {
                    text: close,
                    spaced: false,
                })
            }
            "big" | "Big" | "bigg" | "Bigg" | "bigl" | "bigr" | "Bigl" | "Bigr" | "limits"
            | "nolimits" | "displaystyle" | "textstyle" | "scriptstyle" => None,
            "," => Some(MathNode::Space(0.18)),
            ":" | ">" => Some(MathNode::Space(0.24)),
            ";" => Some(MathNode::Space(0.30)),
            " " => Some(MathNode::Space(0.32)),
            "!" => Some(MathNode::Space(0.0)),
            "quad" => Some(MathNode::Space(0.75)),
            "qquad" => Some(MathNode::Space(1.4)),
            "\\" => Some(MathNode::Space(0.5)),
            "%" | "$" | "#" | "&" | "_" | "{" | "}" => Some(MathNode::Text {
                content: cmd.to_string(),
                bold: false,
            }),
            "sin" | "cos" | "tan" | "cot" | "sec" | "csc" | "arcsin" | "arccos" | "arctan"
            | "sinh" | "cosh" | "tanh" | "ln" | "log" | "exp" | "lim" | "max" | "min" | "sup"
            | "inf" | "det" | "deg" | "arg" | "gcd" | "mod" => Some(MathNode::Text {
                content: cmd.to_string(),
                bold: false,
            }),
            _ => {
                if let Some((op, spaced)) = map_latex_operator(cmd, prev_nodes) {
                    Some(MathNode::Op {
                        text: op.to_string(),
                        spaced,
                    })
                } else if let Some(sym) = map_latex_symbol(cmd) {
                    Some(MathNode::Symbol(sym.to_string()))
                } else {
                    Some(MathNode::Text {
                        content: cmd.to_string(),
                        bold: false,
                    })
                }
            }
        }
    }
}

fn is_unary_position(prev_nodes: &[MathNode]) -> bool {
    match prev_nodes.last() {
        None => true,
        Some(MathNode::Op { text, .. }) => matches!(
            text.as_str(),
            "=" | "<"
                | ">"
                | "≤"
                | "≥"
                | "≠"
                | "≈"
                | "+"
                | "−"
                | "×"
                | "·"
                | "/"
                | "("
                | "["
                | "{"
                | ","
                | ";"
                | ":"
                | "→"
                | "⇒"
        ),
        _ => false,
    }
}

fn map_latex_operator(cmd: &str, prev_nodes: &[MathNode]) -> Option<(&'static str, bool)> {
    let unary = is_unary_position(prev_nodes);
    let mapped = match cmd {
        "le" | "leq" | "leqslant" => ("≤", true),
        "ge" | "geq" | "geqslant" => ("≥", true),
        "ne" | "neq" => ("≠", true),
        "approx" => ("≈", true),
        "equiv" => ("≡", true),
        "sim" => ("∼", true),
        "simeq" | "cong" => ("≅", true),
        "propto" => ("∝", true),
        "ll" => ("≪", true),
        "gg" => ("≫", true),
        "times" => ("×", true),
        "cdot" | "centerdot" => ("·", true),
        "div" => ("÷", true),
        "pm" => ("±", !unary),
        "mp" => ("∓", !unary),
        "to" | "rightarrow" => ("→", true),
        "leftarrow" => ("←", true),
        "leftrightarrow" => ("↔", true),
        "Rightarrow" | "implies" => ("⇒", true),
        "Leftarrow" => ("⇐", true),
        "Leftrightarrow" | "iff" => ("⇔", true),
        "mapsto" => ("↦", true),
        "in" => ("∈", true),
        "notin" => ("∉", true),
        "subset" => ("⊂", true),
        "subseteq" => ("⊆", true),
        "supset" => ("⊃", true),
        "supseteq" => ("⊇", true),
        "cup" => ("∪", true),
        "cap" => ("∩", true),
        "land" | "wedge" => ("∧", true),
        "lor" | "vee" => ("∨", true),
        "mid" => ("|", true),
        "parallel" => ("∥", true),
        "perp" => ("⊥", true),
        _ => return None,
    };
    Some(mapped)
}

fn map_latex_symbol(cmd: &str) -> Option<&'static str> {
    let sym = match cmd {
        // Lowercase Greek
        "alpha" => "α",
        "beta" => "β",
        "gamma" => "γ",
        "delta" => "δ",
        "epsilon" => "ϵ",
        "varepsilon" => "ε",
        "zeta" => "ζ",
        "eta" => "η",
        "theta" => "θ",
        "vartheta" => "ϑ",
        "iota" => "ι",
        "kappa" => "κ",
        "lambda" => "λ",
        "mu" => "μ",
        "nu" => "ν",
        "xi" => "ξ",
        "pi" => "π",
        "varpi" => "ϖ",
        "rho" | "varrho" => "ρ",
        "sigma" => "σ",
        "varsigma" => "ς",
        "tau" => "τ",
        "upsilon" => "υ",
        "phi" => "ϕ",
        "varphi" => "φ",
        "chi" => "χ",
        "psi" => "ψ",
        "omega" => "ω",
        // Uppercase Greek
        "Gamma" => "Γ",
        "Delta" => "Δ",
        "Theta" => "Θ",
        "Lambda" => "Λ",
        "Xi" => "Ξ",
        "Pi" => "Π",
        "Sigma" => "Σ",
        "Upsilon" => "Υ",
        "Phi" => "Φ",
        "Psi" => "Ψ",
        "Omega" => "Ω",
        // Common math & engineering symbols
        "infty" => "∞",
        "partial" => "∂",
        "nabla" => "∇",
        "circ" | "degree" => "°",
        "prime" => "′",
        "forall" => "∀",
        "exists" => "∃",
        "emptyset" | "varnothing" => "∅",
        "neg" | "lnot" => "¬",
        "sum" => "∑",
        "prod" => "∏",
        "int" => "∫",
        "iint" => "∬",
        "iiint" => "∭",
        "oint" => "∮",
        "ldots" | "dots" => "…",
        "cdots" => "⋯",
        "angle" => "∠",
        "triangle" => "△",
        "hbar" => "ℏ",
        "ell" => "ℓ",
        "Re" => "ℜ",
        "Im" => "ℑ",
        "aleph" => "ℵ",
        "therefore" => "∴",
        "because" => "∵",
        "bullet" => "•",
        "star" => "⋆",
        "langle" => "⟨",
        "rangle" => "⟩",
        "Vert" => "‖",
        "vert" => "|",
        _ => return None,
    };
    Some(sym)
}

pub fn parse_math(latex: &str) -> Vec<MathNode> {
    let tokens = tokenize(latex);
    let mut parser = Parser::new(&tokens);
    parser.parse_seq(false, false)
}

/// Converts LaTeX math into clean, readable Unicode plain text (for copy/paste,
/// accessibility labels, and non-GPUI fallbacks).
pub fn math_to_plain_text(latex: &str) -> String {
    let nodes = parse_math(latex);
    nodes_to_plain(&nodes)
}

fn nodes_to_plain(nodes: &[MathNode]) -> String {
    let mut out = String::new();
    for node in nodes {
        node_to_plain(node, &mut out);
    }
    out
}

fn node_to_plain(node: &MathNode, out: &mut String) {
    match node {
        MathNode::Var(s) | MathNode::Number(s) | MathNode::Symbol(s) => out.push_str(s),
        MathNode::Text { content, .. } => out.push_str(content),
        MathNode::Op { text, spaced } => {
            if *spaced {
                if !out.is_empty() && !out.ends_with(' ') {
                    out.push(' ');
                }
                out.push_str(text);
                out.push(' ');
            } else {
                out.push_str(text);
            }
        }
        MathNode::Space(em) => {
            if *em > 0.05 && !out.ends_with(' ') {
                out.push(if *em < 0.22 { '\u{2009}' } else { ' ' });
            }
        }
        MathNode::Script { base, sub, sup } => {
            node_to_plain(base, out);
            if let Some(sub_nodes) = sub {
                let s = nodes_to_plain(sub_nodes);
                if !s.is_empty() {
                    if let Some(uni) = try_unicode_sub(&s) {
                        out.push_str(&uni);
                    } else {
                        out.push('_');
                        out.push_str(&s);
                    }
                }
            }
            if let Some(sup_nodes) = sup {
                let s = nodes_to_plain(sup_nodes);
                if s == "°" {
                    out.push('°');
                } else if !s.is_empty() {
                    if let Some(uni) = try_unicode_sup(&s) {
                        out.push_str(&uni);
                    } else {
                        out.push('^');
                        out.push_str(&s);
                    }
                }
            }
        }
        MathNode::Frac { num, den } => {
            let n = nodes_to_plain(num);
            let d = nodes_to_plain(den);
            let wrap_n = n.contains(' ');
            let wrap_d = d.contains(' ');
            if wrap_n {
                out.push('(');
            }
            out.push_str(n.trim());
            if wrap_n {
                out.push(')');
            }
            out.push('/');
            if wrap_d {
                out.push('(');
            }
            out.push_str(d.trim());
            if wrap_d {
                out.push(')');
            }
        }
        MathNode::Sqrt { index, radicand } => {
            if let Some(idx) = index {
                let idx_s = nodes_to_plain(idx);
                if let Some(uni) = try_unicode_sup(&idx_s) {
                    out.push_str(&uni);
                } else {
                    out.push_str(&idx_s);
                }
            }
            out.push('√');
            let r = nodes_to_plain(radicand);
            if r.chars().count() > 1 {
                out.push('(');
                out.push_str(r.trim());
                out.push(')');
            } else {
                out.push_str(&r);
            }
        }
        MathNode::Accent { kind, body } => {
            let b = nodes_to_plain(body);
            out.push_str(&apply_accent_unicode(&b, kind));
        }
        MathNode::Delim { open, close, body } => {
            out.push_str(open);
            for child in body {
                node_to_plain(child, out);
            }
            out.push_str(close);
        }
        MathNode::Group(children) => {
            for child in children {
                node_to_plain(child, out);
            }
        }
    }
}

fn apply_accent_unicode(text: &str, kind: &AccentKind) -> String {
    let combining = match kind {
        AccentKind::Dot => '\u{0307}',
        AccentKind::DDot => '\u{0308}',
        AccentKind::Bar | AccentKind::Overline => '\u{0304}',
        AccentKind::Vec => '\u{20D7}',
        AccentKind::Hat => '\u{0302}',
        AccentKind::Tilde => '\u{0303}',
    };
    if text.chars().count() == 1 {
        let mut s = text.to_string();
        s.push(combining);
        s
    } else {
        text.to_string()
    }
}

fn try_unicode_sub(s: &str) -> Option<String> {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        let mapped = match c {
            '0' => '₀',
            '1' => '₁',
            '2' => '₂',
            '3' => '₃',
            '4' => '₄',
            '5' => '₅',
            '6' => '₆',
            '7' => '₇',
            '8' => '₈',
            '9' => '₉',
            '+' => '₊',
            '-' | '−' => '₋',
            '=' => '₌',
            '(' => '₍',
            ')' => '₎',
            'a' => 'ₐ',
            'e' => 'ₑ',
            'h' => 'ₕ',
            'i' => 'ᵢ',
            'j' => 'ⱼ',
            'k' => 'ₖ',
            'l' => 'ₗ',
            'm' => 'ₘ',
            'n' => 'ₙ',
            'o' => 'ₒ',
            'p' => 'ₚ',
            'r' => 'ᵣ',
            's' => 'ₛ',
            't' => 'ₜ',
            'u' => 'ᵤ',
            'v' => 'ᵥ',
            'x' => 'ₓ',
            _ => return None,
        };
        out.push(mapped);
    }
    Some(out)
}

fn try_unicode_sup(s: &str) -> Option<String> {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        let mapped = match c {
            '0' => '⁰',
            '1' => '¹',
            '2' => '²',
            '3' => '³',
            '4' => '⁴',
            '5' => '⁵',
            '6' => '⁶',
            '7' => '⁷',
            '8' => '⁸',
            '9' => '⁹',
            '+' => '⁺',
            '-' | '−' => '⁻',
            '=' => '⁼',
            '(' => '⁽',
            ')' => '⁾',
            'n' => 'ⁿ',
            'i' => 'ⁱ',
            _ => return None,
        };
        out.push(mapped);
    }
    Some(out)
}

fn is_degree_only(nodes: &[MathNode]) -> bool {
    matches!(nodes, [MathNode::Symbol(s)] if s == "°")
}

/// Renders parsed math nodes inline as a native GPUI element sized to `font_size`.
pub fn render_inline_math(nodes: &[MathNode], font_size: Pixels, color: Hsla) -> AnyElement {
    let size_f32: f32 = font_size.into();
    let line_h = px((size_f32 * 1.24).max(12.0));
    h_flex()
        .items_center()
        .px(px(1.5))
        .text_size(font_size)
        .line_height(line_h)
        .text_color(color)
        .children(nodes.iter().map(|n| render_node(n, size_f32, color, false)))
        .into_any_element()
}

/// Renders display-mode math (`$$ ... $$`) inside a centered, subtly framed formula box.
pub fn render_block_math(nodes: &[MathNode], cx: &App) -> AnyElement {
    let dark = cx.theme().is_dark();
    let bg = if dark {
        cx.theme().secondary.opacity(0.45)
    } else {
        cx.theme().muted.opacity(0.65)
    };
    let border = cx.theme().border.opacity(0.85);
    let fg = cx.theme().foreground;
    let font_size = 16.5_f32;

    div()
        .w_full()
        .my_2()
        .px_4()
        .py_3()
        .rounded(cx.theme().radius)
        .bg(bg)
        .border_1()
        .border_color(border)
        .flex()
        .items_center()
        .justify_center()
        .child(
            h_flex()
                .items_center()
                .flex_wrap()
                .justify_center()
                .text_size(px(font_size))
                .line_height(px(font_size * 1.3))
                .text_color(fg)
                .children(nodes.iter().map(|n| render_node(n, font_size, fg, true))),
        )
        .into_any_element()
}

fn render_node(node: &MathNode, font_size: f32, color: Hsla, display: bool) -> AnyElement {
    let line_h = px((font_size * 1.18).max(10.0));
    match node {
        MathNode::Var(v) => div()
            .italic()
            .text_size(px(font_size))
            .line_height(line_h)
            .text_color(color)
            .child(v.clone())
            .into_any_element(),
        MathNode::Number(n) => div()
            .text_size(px(font_size))
            .line_height(line_h)
            .text_color(color)
            .child(n.clone())
            .into_any_element(),
        MathNode::Symbol(s) => {
            let is_big_op = matches!(s.as_str(), "∑" | "∏" | "∫" | "∬" | "∭" | "∮");
            let sym_size = if is_big_op {
                font_size * if display { 1.38 } else { 1.15 }
            } else {
                font_size
            };
            div()
                .text_size(px(sym_size))
                .line_height(px((sym_size * 1.12).max(10.0)))
                .text_color(color)
                .when(is_big_op, |d| d.px(px(1.5)))
                .child(s.clone())
                .into_any_element()
        }
        MathNode::Op { text, spaced } => {
            let pad = if *spaced {
                (font_size * 0.20).clamp(2.0, 5.0)
            } else if text == "," || text == ";" {
                0.0
            } else {
                0.5
            };
            let pr = if text == "," || text == ";" {
                (font_size * 0.18).clamp(2.0, 4.0)
            } else {
                pad
            };
            div()
                .pl(px(pad))
                .pr(px(pr))
                .text_size(px(font_size))
                .line_height(line_h)
                .text_color(color)
                .child(text.clone())
                .into_any_element()
        }
        MathNode::Text { content, bold } => {
            let mut d = div()
                .text_size(px(font_size))
                .line_height(line_h)
                .text_color(color);
            if *bold {
                d = d.font_semibold();
            }
            d.child(content.clone()).into_any_element()
        }
        MathNode::Space(em) => div()
            .w(px((font_size * *em).max(0.0)))
            .h(px(1.0))
            .into_any_element(),
        MathNode::Script { base, sub, sup } => {
            let base_el = render_node(base, font_size, color, display);
            // Special ergonomic case: `180^\circ` -> crisp upright `180°` without shrinking °.
            if sub.is_none() && sup.as_deref().is_some_and(is_degree_only) {
                return h_flex()
                    .items_center()
                    .child(base_el)
                    .child(
                        div()
                            .text_size(px(font_size))
                            .line_height(line_h)
                            .text_color(color)
                            .child("°"),
                    )
                    .into_any_element();
            }

            let script_size = (font_size * 0.72).max(9.5);
            let script_lh = px((script_size * 1.08).max(9.5));

            match (sub.as_deref(), sup.as_deref()) {
                (Some(sub_nodes), Some(sup_nodes)) => h_flex()
                    .items_center()
                    .child(base_el)
                    .child(
                        v_flex()
                            .pl(px(0.5))
                            .items_start()
                            .justify_center()
                            .child(
                                h_flex()
                                    .items_center()
                                    .text_size(px(script_size))
                                    .line_height(script_lh)
                                    .children(
                                        sup_nodes
                                            .iter()
                                            .map(|n| render_node(n, script_size, color, false)),
                                    ),
                            )
                            .child(
                                h_flex()
                                    .items_center()
                                    .text_size(px(script_size))
                                    .line_height(script_lh)
                                    .children(
                                        sub_nodes
                                            .iter()
                                            .map(|n| render_node(n, script_size, color, false)),
                                    ),
                            ),
                    )
                    .into_any_element(),
                (Some(sub_nodes), None) => h_flex()
                    .items_center()
                    .child(base_el)
                    .child(
                        h_flex()
                            .items_center()
                            .pl(px(0.5))
                            .pt(px((font_size * 0.34).max(3.0)))
                            .text_size(px(script_size))
                            .line_height(script_lh)
                            .children(
                                sub_nodes
                                    .iter()
                                    .map(|n| render_node(n, script_size, color, false)),
                            ),
                    )
                    .into_any_element(),
                (None, Some(sup_nodes)) => h_flex()
                    .items_center()
                    .child(base_el)
                    .child(
                        h_flex()
                            .items_center()
                            .pl(px(0.5))
                            .pb(px((font_size * 0.36).max(3.0)))
                            .text_size(px(script_size))
                            .line_height(script_lh)
                            .children(
                                sup_nodes
                                    .iter()
                                    .map(|n| render_node(n, script_size, color, false)),
                            ),
                    )
                    .into_any_element(),
                (None, None) => base_el,
            }
        }
        MathNode::Frac { num, den } => {
            let frac_size = (font_size * if display { 0.90 } else { 0.80 }).max(10.0);
            let frac_lh = px((frac_size * 1.12).max(10.0));
            v_flex()
                .mx(px(2.5))
                .items_center()
                .justify_center()
                .child(
                    h_flex()
                        .items_center()
                        .justify_center()
                        .px(px(2.5))
                        .pb(px(1.0))
                        .text_size(px(frac_size))
                        .line_height(frac_lh)
                        .children(num.iter().map(|n| render_node(n, frac_size, color, false))),
                )
                .child(div().w_full().h(px(1.0)).bg(color.opacity(0.8)))
                .child(
                    h_flex()
                        .items_center()
                        .justify_center()
                        .px(px(2.5))
                        .pt(px(1.0))
                        .text_size(px(frac_size))
                        .line_height(frac_lh)
                        .children(den.iter().map(|n| render_node(n, frac_size, color, false))),
                )
                .into_any_element()
        }
        MathNode::Sqrt { index, radicand } => {
            let idx_size = (font_size * 0.65).max(9.0);
            h_flex()
                .items_center()
                .mx(px(1.0))
                .when_some(index.as_deref(), |row, idx| {
                    row.child(
                        h_flex()
                            .items_center()
                            .pb(px((font_size * 0.38).max(3.0)))
                            .mr(px(-1.0))
                            .text_size(px(idx_size))
                            .line_height(px(idx_size))
                            .children(idx.iter().map(|n| render_node(n, idx_size, color, false))),
                    )
                })
                .child(
                    div()
                        .text_size(px(font_size * 1.08))
                        .line_height(line_h)
                        .text_color(color)
                        .child("√"),
                )
                .child(
                    h_flex()
                        .items_center()
                        .border_t_1()
                        .border_color(color.opacity(0.8))
                        .px(px(2.0))
                        .pt(px(0.5))
                        .children(
                            radicand
                                .iter()
                                .map(|n| render_node(n, font_size * 0.96, color, false)),
                        ),
                )
                .into_any_element()
        }
        MathNode::Accent { kind, body } => match kind {
            AccentKind::Overline | AccentKind::Bar if body.len() > 1 => h_flex()
                .items_center()
                .border_t_1()
                .border_color(color.opacity(0.85))
                .pt(px(0.5))
                .children(body.iter().map(|n| render_node(n, font_size, color, false)))
                .into_any_element(),
            _ => {
                let plain = nodes_to_plain(body);
                if plain.chars().count() == 1 {
                    let accented = apply_accent_unicode(&plain, kind);
                    let is_alpha = plain.chars().all(char::is_alphabetic);
                    div()
                        .when(is_alpha, |d| d.italic())
                        .text_size(px(font_size))
                        .line_height(line_h)
                        .text_color(color)
                        .child(accented)
                        .into_any_element()
                } else {
                    h_flex()
                        .items_center()
                        .border_t_1()
                        .border_color(color.opacity(0.85))
                        .pt(px(0.5))
                        .children(body.iter().map(|n| render_node(n, font_size, color, false)))
                        .into_any_element()
                }
            }
        },
        MathNode::Delim { open, close, body } => h_flex()
            .items_center()
            .when(!open.is_empty(), |row| {
                row.child(
                    div()
                        .text_size(px(font_size))
                        .line_height(line_h)
                        .text_color(color)
                        .child(open.clone()),
                )
            })
            .children(
                body.iter()
                    .map(|n| render_node(n, font_size, color, display)),
            )
            .when(!close.is_empty(), |row| {
                row.child(
                    div()
                        .text_size(px(font_size))
                        .line_height(line_h)
                        .text_color(color)
                        .child(close.clone()),
                )
            })
            .into_any_element(),
        MathNode::Group(children) => h_flex()
            .items_center()
            .children(
                children
                    .iter()
                    .map(|n| render_node(n, font_size, color, display)),
            )
            .into_any_element(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thermodynamics_formulas_parse_and_render_to_clean_unicode() {
        assert_eq!(math_to_plain_text(r"\rho"), "ρ");
        assert_eq!(math_to_plain_text(r"v_f = v_g"), "v_f = v_g");
        assert_eq!(math_to_plain_text(r"h_{fg} = 0"), "h_fg = 0");
        assert_eq!(math_to_plain_text(r"0 \le x \le 1"), "0 ≤ x ≤ 1");
        assert_eq!(
            math_to_plain_text(r"x = m_{buhar} / m_{toplam}"),
            "x = m_buhar/mₜₒₚₗₐₘ"
        );
        assert_eq!(
            math_to_plain_text(r"y = y_f + x \cdot y_{fg}"),
            "y = y_f + x · y_fg"
        );
        assert_eq!(
            math_to_plain_text(r"R_u = 8.31447\text{ kJ/kmol}\cdot\text{K}"),
            "Rᵤ = 8.31447 kJ/kmol · K"
        );
        assert_eq!(math_to_plain_text(r"180^\circ\text{C}"), "180°C");
        assert_eq!(math_to_plain_text(r"v \approx v_f"), "v ≈ v_f");
        assert_eq!(
            math_to_plain_text(r"22\,064\text{ kPa}"),
            "22\u{2009}064 kPa"
        );
        assert_eq!(
            math_to_plain_text(r"0.003106\text{ m}^3/\text{kg}"),
            "0.003106 m³/kg"
        );
        assert_eq!(
            math_to_plain_text(r"h = 640.09 + 0.4 \times 2108.0 = 1483.29\text{ kJ/kg}"),
            "h = 640.09 + 0.4 × 2108.0 = 1483.29 kJ/kg"
        );
    }

    #[test]
    fn fractions_roots_accents_and_delimiters_parse() {
        let frac = parse_math(r"\frac{\dot{Q}}{\dot{m}} = h_2 - h_1");
        assert!(matches!(frac.first(), Some(MathNode::Frac { .. })));
        assert_eq!(math_to_plain_text(r"\frac{a+b}{c}"), "(a + b)/c");
        assert_eq!(math_to_plain_text(r"\sqrt{x^2 + 1}"), "√(x² + 1)");
        assert_eq!(math_to_plain_text(r"\sqrt[3]{V}"), "³√V");
        assert_eq!(math_to_plain_text(r"\left(T, P\right)"), "(T,P)");
        assert_eq!(math_to_plain_text(r"\dot{m}"), "m\u{0307}");
    }

    #[test]
    fn delimiter_preprocessor_normalizes_latex_and_skips_code() {
        let src = "Inline \\(v_f = v_g\\) and code `\\(not math\\)`.\n```\n\\[not block\\]\n```\nBlock: \\[h_{fg} = 0\\]";
        let out = preprocess_math_delimiters(src);
        assert!(out.contains("Inline $v_f = v_g$ and code `\\(not math\\)`."));
        assert!(out.contains("\\[not block\\]"));
        assert!(out.contains("$$\nh_{fg} = 0\n$$"));
    }

    #[test]
    fn currency_guard_ignores_dollar_prose_but_accepts_math() {
        assert!(!looks_like_math("5 and "));
        assert!(!looks_like_math("10 to "));
        assert!(looks_like_math("T"));
        assert!(looks_like_math(r"\rho"));
        assert!(looks_like_math(r"500\text{ kPa}"));
        assert!(looks_like_math("v_f = v_g"));
        assert!(looks_like_math("0 \\le x \\le 1"));
    }
}
