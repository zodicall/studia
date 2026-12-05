//! Yerel PDF dışa aktarma: sistemdeki bir TrueType yazı tipini (Identity-H, ToUnicode ile)
//! gömer; tablo, çubuk grafik, akış ve kavram haritasını vektör olarak çizer.

use super::{Block, Kind, Notes, format_value};
use crate::i18n::Lang;
use lopdf::content::{Content, Operation};
use lopdf::{Dictionary, Document, Object, ObjectId, Stream, StringFormat, dictionary};
use std::collections::BTreeMap;
use std::path::PathBuf;
use ttf_parser::{Face, GlyphId};

const PAGE_W: f32 = 595.28;
const PAGE_H: f32 = 841.89;
const MARGIN: f32 = 50.0;
const CONTENT_W: f32 = PAGE_W - 2.0 * MARGIN;
const BOTTOM: f32 = MARGIN + 18.0;

type Rgb = [f32; 3];
const INK: Rgb = [0.12, 0.14, 0.2];
const MUTED: Rgb = [0.42, 0.45, 0.52];
const ACCENT: Rgb = [0.31, 0.27, 0.9];
const ACCENT_SOFT: Rgb = [0.93, 0.93, 1.0];
const GRID: Rgb = [0.8, 0.82, 0.88];
const ZEBRA: Rgb = [0.975, 0.977, 0.99];
const WHITE: Rgb = [1.0, 1.0, 1.0];

fn callout_colors(kind: Kind) -> (Rgb, Rgb) {
    match kind {
        Kind::Formula => ([0.45, 0.3, 0.8], [0.96, 0.94, 1.0]),
        Kind::Tip => ([0.1, 0.55, 0.35], [0.92, 0.98, 0.94]),
        Kind::Warning => ([0.85, 0.42, 0.08], [1.0, 0.95, 0.9]),
        _ => ([0.2, 0.42, 0.85], [0.93, 0.96, 1.0]),
    }
}

/// Aday yazı tipi dosyaları (normal, kalın). `STUDIA_PDF_FONT` önce denenir.
fn font_candidates() -> Vec<(PathBuf, Option<PathBuf>)> {
    let mut out = Vec::new();
    if let Ok(custom) = std::env::var("STUDIA_PDF_FONT")
        && !custom.trim().is_empty()
    {
        let bold = std::env::var("STUDIA_PDF_FONT_BOLD")
            .ok()
            .map(PathBuf::from);
        out.push((PathBuf::from(custom.trim()), bold));
    }
    if let Ok(windir) = std::env::var("WINDIR") {
        let fonts = PathBuf::from(windir).join("Fonts");
        for (regular, bold) in [
            ("segoeui.ttf", "segoeuib.ttf"),
            ("arial.ttf", "arialbd.ttf"),
            ("calibri.ttf", "calibrib.ttf"),
            ("tahoma.ttf", "tahomabd.ttf"),
        ] {
            out.push((fonts.join(regular), Some(fonts.join(bold))));
        }
    }
    for (regular, bold) in [
        (
            "/System/Library/Fonts/Supplemental/Arial.ttf",
            "/System/Library/Fonts/Supplemental/Arial Bold.ttf",
        ),
        ("/Library/Fonts/Arial.ttf", "/Library/Fonts/Arial Bold.ttf"),
        (
            "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
        ),
        (
            "/usr/share/fonts/TTF/DejaVuSans.ttf",
            "/usr/share/fonts/TTF/DejaVuSans-Bold.ttf",
        ),
        (
            "/usr/share/fonts/dejavu/DejaVuSans.ttf",
            "/usr/share/fonts/dejavu/DejaVuSans-Bold.ttf",
        ),
        (
            "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
            "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf",
        ),
        (
            "/usr/share/fonts/liberation-sans/LiberationSans-Regular.ttf",
            "/usr/share/fonts/liberation-sans/LiberationSans-Bold.ttf",
        ),
        (
            "/usr/share/fonts/truetype/noto/NotoSans-Regular.ttf",
            "/usr/share/fonts/truetype/noto/NotoSans-Bold.ttf",
        ),
    ] {
        out.push((PathBuf::from(regular), Some(PathBuf::from(bold))));
    }
    out
}

/// Glyf tabanlı (FontFile2 olarak gömülebilen) tek yüzlü bir .ttf ise baytlarını döndürür.
fn load_truetype(path: &PathBuf) -> Option<Vec<u8>> {
    let bytes = std::fs::read(path).ok()?;
    let face = Face::parse(&bytes, 0).ok()?;
    let usable = face.tables().glyf.is_some()
        && face.glyph_index('ş').is_some()
        && face.glyph_index('ğ').is_some();
    usable.then_some(bytes)
}

fn find_fonts() -> Option<(Vec<u8>, Option<Vec<u8>>)> {
    font_candidates().into_iter().find_map(|(regular, bold)| {
        let regular = load_truetype(&regular)?;
        let bold = bold.as_ref().and_then(load_truetype);
        Some((regular, bold))
    })
}

struct Font<'a> {
    face: Face<'a>,
    bytes: &'a [u8],
    upem: f32,
    used: BTreeMap<u16, char>,
}

impl<'a> Font<'a> {
    fn new(bytes: &'a [u8]) -> Option<Self> {
        let face = Face::parse(bytes, 0).ok()?;
        let upem = f32::from(face.units_per_em());
        Some(Self {
            face,
            bytes,
            upem,
            used: BTreeMap::new(),
        })
    }

    fn glyph(&self, ch: char) -> u16 {
        self.face
            .glyph_index(ch)
            .or_else(|| self.face.glyph_index('?'))
            .map_or(0, |g| g.0)
    }

    fn advance(&self, gid: u16) -> f32 {
        f32::from(self.face.glyph_hor_advance(GlyphId(gid)).unwrap_or(0))
    }

    fn width(&self, text: &str, size: f32) -> f32 {
        text.chars()
            .map(|c| self.advance(self.glyph(c)))
            .sum::<f32>()
            * size
            / self.upem
    }

    fn encode(&mut self, text: &str) -> Vec<u8> {
        let mut out = Vec::with_capacity(text.len() * 2);
        for ch in text.chars() {
            let gid = self.glyph(ch);
            self.used.entry(gid).or_insert(ch);
            out.extend_from_slice(&gid.to_be_bytes());
        }
        out
    }

    fn scaled(&self, v: i16) -> i64 {
        (f32::from(v) * 1000.0 / self.upem).round() as i64
    }
}

/// Markdown/LaTeX işaretlerini PDF için düz metne çevirir.
pub fn plain(text: &str) -> String {
    const SYMBOLS: [(&str, &str); 34] = [
        ("\\times", "×"),
        ("\\cdot", "·"),
        ("\\div", "÷"),
        ("\\pm", "±"),
        ("\\leq", "≤"),
        ("\\geq", "≥"),
        ("\\le", "≤"),
        ("\\ge", "≥"),
        ("\\neq", "≠"),
        ("\\approx", "≈"),
        ("\\infty", "∞"),
        ("\\rightarrow", "→"),
        ("\\to", "→"),
        ("\\Rightarrow", "⇒"),
        ("\\Delta", "Δ"),
        ("\\delta", "δ"),
        ("\\alpha", "α"),
        ("\\beta", "β"),
        ("\\gamma", "γ"),
        ("\\theta", "θ"),
        ("\\lambda", "λ"),
        ("\\mu", "μ"),
        ("\\pi", "π"),
        ("\\rho", "ρ"),
        ("\\sigma", "σ"),
        ("\\Sigma", "Σ"),
        ("\\omega", "ω"),
        ("\\Omega", "Ω"),
        ("\\sum", "Σ"),
        ("\\int", "∫"),
        ("\\sqrt", "√"),
        ("\\degree", "°"),
        ("^\\circ", "°"),
        ("\\%", "%"),
    ];
    let mut s = text.to_string();
    for (from, to) in [("\\(", ""), ("\\)", ""), ("\\[", ""), ("\\]", ""), ("\\,", " "), ("\\;", " "), ("\\!", ""), ("\\ ", " ")] {
        s = s.replace(from, to);
    }
    // _{sh} / _b → alt simge; ^{2} zaten aşağıda.
    let sub = |c: char| match c {
        '0'..='9' => char::from_u32(0x2080 + c as u32 - '0' as u32),
        _ => None,
    };
    let mut cleaned = String::with_capacity(s.len());
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c == '_' && it.peek() == Some(&'{') {
            let mut inner = String::new();
            it.next();
            for d in it.by_ref() {
                if d == '}' {
                    break;
                }
                inner.push(d);
            }
            if inner.chars().all(|d| sub(d).is_some()) {
                cleaned.extend(inner.chars().filter_map(sub));
            } else {
                cleaned.push('_');
                cleaned.push_str(&inner);
            }
        } else {
            cleaned.push(c);
        }
    }
    s = cleaned;
    for (from, to) in SYMBOLS {
        // "\Delta U" gibi komutlar ardından gelen boşluğu da yutar.
        if to.chars().all(|c| ('\u{0391}'..='\u{03C9}').contains(&c)) {
            s = s.replace(&format!("{from} "), to);
        }
        s = s.replace(from, to);
    }
    // \frac{a}{b} → (a)/(b); \text{x} → x
    while let Some(pos) = s.find("\\frac{") {
        let rest = &s[pos + 6..];
        let Some(mid) = rest.find("}{") else { break };
        let after = &rest[mid + 2..];
        let Some(end) = after.find('}') else { break };
        let replaced = format!("({})/({})", &rest[..mid], &after[..end]);
        s = format!("{}{}{}", &s[..pos], replaced, &after[end + 1..]);
    }
    for cmd in ["\\text", "\\mathrm", "\\mathbf", "\\left", "\\right"] {
        s = s.replace(cmd, "");
    }
    for (from, to) in [("^2", "²"), ("^3", "³"), ("^{2}", "²"), ("^{3}", "³")] {
        s = s.replace(from, to);
    }
    s.chars()
        .filter(|c| !matches!(c, '$' | '{' | '}' | '\\' | '\u{0060}'))
        .collect::<String>()
        .replace("**", "")
        .replace("__", "")
}

struct Painter<'a> {
    regular: Font<'a>,
    bold: Option<Font<'a>>,
    pages: Vec<Vec<Operation>>,
    ops: Vec<Operation>,
    y: f32,
}

fn op(name: &str, operands: Vec<Object>) -> Operation {
    Operation::new(name, operands)
}

fn reals(values: &[f32]) -> Vec<Object> {
    values.iter().map(|v| Object::Real(*v)).collect()
}

impl<'a> Painter<'a> {
    fn font(&self, bold: bool) -> &Font<'a> {
        match (&self.bold, bold) {
            (Some(b), true) => b,
            _ => &self.regular,
        }
    }

    fn width(&self, text: &str, size: f32, bold: bool) -> f32 {
        self.font(bold).width(text, size)
    }

    fn new_page(&mut self) {
        let done = std::mem::take(&mut self.ops);
        self.pages.push(done);
        self.y = PAGE_H - MARGIN;
    }

    fn ensure(&mut self, height: f32) {
        if self.y - height < BOTTOM && self.y < PAGE_H - MARGIN - 1.0 {
            self.new_page();
        }
    }

    fn text(&mut self, x: f32, y: f32, size: f32, bold: bool, color: Rgb, text: &str) {
        let fake_bold = bold && self.bold.is_none();
        let (name, bytes) = match (&mut self.bold, bold) {
            (Some(b), true) => ("F2", b.encode(text)),
            _ => ("F1", self.regular.encode(text)),
        };
        self.ops.push(op("BT", vec![]));
        self.ops.push(op("rg", reals(&color)));
        if fake_bold {
            self.ops.push(op("RG", reals(&color)));
            self.ops.push(op("w", vec![Object::Real(size * 0.03)]));
            self.ops.push(op("Tr", vec![2.into()]));
        }
        self.ops.push(op(
            "Tf",
            vec![Object::Name(name.into()), Object::Real(size)],
        ));
        self.ops.push(op("Td", reals(&[x, y])));
        self.ops.push(op(
            "Tj",
            vec![Object::String(bytes, StringFormat::Hexadecimal)],
        ));
        if fake_bold {
            self.ops.push(op("Tr", vec![0.into()]));
        }
        self.ops.push(op("ET", vec![]));
    }

    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, fill: Option<Rgb>, stroke: Option<Rgb>) {
        self.ops.push(op("q", vec![]));
        if let Some(c) = fill {
            self.ops.push(op("rg", reals(&c)));
        }
        if let Some(c) = stroke {
            self.ops.push(op("RG", reals(&c)));
            self.ops.push(op("w", vec![Object::Real(0.6)]));
        }
        self.ops.push(op("re", reals(&[x, y, w, h])));
        let paint = match (fill, stroke) {
            (Some(_), Some(_)) => "B",
            (Some(_), None) => "f",
            _ => "S",
        };
        self.ops.push(op(paint, vec![]));
        self.ops.push(op("Q", vec![]));
    }

    fn line(&mut self, from: (f32, f32), to: (f32, f32), color: Rgb, width: f32) {
        self.ops.push(op("q", vec![]));
        self.ops.push(op("RG", reals(&color)));
        self.ops.push(op("w", vec![Object::Real(width)]));
        self.ops.push(op("m", reals(&[from.0, from.1])));
        self.ops.push(op("l", reals(&[to.0, to.1])));
        self.ops.push(op("S", vec![]));
        self.ops.push(op("Q", vec![]));
    }

    fn arrow_down(&mut self, x: f32, top: f32, bottom: f32, color: Rgb) {
        self.line((x, top), (x, bottom + 4.0), color, 1.2);
        self.ops.push(op("q", vec![]));
        self.ops.push(op("rg", reals(&color)));
        self.ops.push(op("m", reals(&[x - 4.0, bottom + 5.0])));
        self.ops.push(op("l", reals(&[x + 4.0, bottom + 5.0])));
        self.ops.push(op("l", reals(&[x, bottom])));
        self.ops.push(op("h", vec![]));
        self.ops.push(op("f", vec![]));
        self.ops.push(op("Q", vec![]));
    }

    /// Kelime sınırında satır kırma; tek başına sığmayan kelime harf harf bölünür.
    fn wrap(&self, text: &str, size: f32, bold: bool, max_w: f32) -> Vec<String> {
        let mut lines = Vec::new();
        for para in text.split('\n') {
            let mut line = String::new();
            for word in para.split_whitespace() {
                let candidate = if line.is_empty() {
                    word.to_string()
                } else {
                    format!("{line} {word}")
                };
                if self.width(&candidate, size, bold) <= max_w {
                    line = candidate;
                    continue;
                }
                if !line.is_empty() {
                    lines.push(std::mem::take(&mut line));
                }
                if self.width(word, size, bold) <= max_w {
                    line = word.to_string();
                    continue;
                }
                for ch in word.chars() {
                    let mut next = line.clone();
                    next.push(ch);
                    if self.width(&next, size, bold) > max_w && !line.is_empty() {
                        lines.push(std::mem::take(&mut line));
                        line.push(ch);
                    } else {
                        line = next;
                    }
                }
            }
            if !line.is_empty() {
                lines.push(line);
            }
        }
        if lines.is_empty() {
            lines.push(String::new());
        }
        lines
    }

    /// Satır satır yazar; sayfa biterse yeni sayfaya geçer.
    #[allow(clippy::too_many_arguments)]
    fn paragraph(&mut self, x: f32, max_w: f32, size: f32, bold: bool, color: Rgb, text: &str) {
        let leading = size * 1.38;
        for line in self.wrap(text, size, bold, max_w) {
            self.ensure(leading);
            self.y -= leading;
            self.text(x, self.y + size * 0.28, size, bold, color, &line);
        }
    }

    fn caption(&mut self, title: &str, accent: Rgb) {
        if title.trim().is_empty() {
            return;
        }
        self.ensure(40.0);
        self.y -= 6.0;
        self.paragraph(MARGIN, CONTENT_W, 11.5, true, accent, title);
        self.y -= 4.0;
    }

    fn section(&mut self, block: &Block) {
        self.ensure(50.0);
        self.y -= 10.0;
        self.paragraph(MARGIN, CONTENT_W, 13.5, true, ACCENT, &plain(&block.title));
        self.y -= 3.0;
        self.line(
            (MARGIN, self.y),
            (MARGIN + CONTENT_W, self.y),
            ACCENT_SOFT,
            1.2,
        );
        self.y -= 4.0;
        if !block.text.is_empty() {
            self.paragraph(MARGIN, CONTENT_W, 10.5, false, INK, &plain(&block.text));
        }
        for item in &block.items {
            self.bullet(MARGIN, CONTENT_W, &plain(item), ACCENT);
        }
    }

    fn bullet(&mut self, x: f32, max_w: f32, text: &str, color: Rgb) {
        let size = 10.5;
        let leading = size * 1.38;
        let lines = self.wrap(text, size, false, max_w - 14.0);
        for (i, line) in lines.iter().enumerate() {
            self.ensure(leading);
            self.y -= leading;
            if i == 0 {
                self.rect(x + 3.0, self.y + 5.0, 3.6, 3.6, Some(color), None);
            }
            self.text(x + 14.0, self.y + size * 0.28, size, false, INK, line);
        }
    }

    fn callout(&mut self, kind: Kind, block: &Block, lang: Lang) {
        let (accent, bg) = callout_colors(kind);
        let pad = 9.0;
        let inner_w = CONTENT_W - 2.0 * pad - 4.0;
        let head = if block.title.is_empty() {
            kind.label(lang).to_string()
        } else {
            format!("{} · {}", kind.label(lang), plain(&block.title))
        };
        let size = 10.5;
        let leading = size * 1.38;
        let head_lines = self.wrap(&head, 10.5, true, inner_w);
        let mut body = Vec::new();
        if !block.text.is_empty() {
            body.extend(self.wrap(&plain(&block.text), size, false, inner_w));
        }
        for item in &block.items {
            for (i, line) in self
                .wrap(&plain(item), size, false, inner_w - 10.0)
                .into_iter()
                .enumerate()
            {
                body.push(if i == 0 {
                    format!("• {line}")
                } else {
                    format!("   {line}")
                });
            }
        }
        let height = 2.0 * pad + (head_lines.len() + body.len()) as f32 * leading;
        self.ensure(height.min(PAGE_H - 2.0 * MARGIN - 40.0) + 8.0);
        self.y -= 8.0;
        let top = self.y;
        let bottom = (top - height).max(BOTTOM - 10.0);
        self.rect(MARGIN, bottom, CONTENT_W, top - bottom, Some(bg), None);
        self.rect(MARGIN, bottom, 3.5, top - bottom, Some(accent), None);
        self.y -= pad;
        for line in head_lines {
            self.y -= leading;
            self.text(MARGIN + pad + 4.0, self.y + 3.0, 10.5, true, accent, &line);
        }
        for line in body {
            if self.y - leading < BOTTOM - 10.0 {
                break;
            }
            self.y -= leading;
            self.text(MARGIN + pad + 4.0, self.y + 3.0, size, false, INK, &line);
        }
        self.y = bottom;
    }

    fn table(&mut self, block: &Block) {
        self.caption(&plain(&block.title), ACCENT);
        let cols = block.headers.len().max(1);
        let col_w = CONTENT_W / cols as f32;
        let size = 9.5;
        let leading = size * 1.35;
        let wrap_row = |p: &Self, cells: &[String], bold: bool| -> Vec<Vec<String>> {
            cells
                .iter()
                .map(|c| p.wrap(&plain(c), size, bold, col_w - 10.0))
                .collect()
        };
        let header = wrap_row(self, &block.headers, true);
        let draw_row = |p: &mut Self, cells: &[Vec<String>], bold: bool, fill: Option<Rgb>| {
            let lines = cells.iter().map(Vec::len).max().unwrap_or(1);
            let h = lines as f32 * leading + 8.0;
            let top = p.y;
            p.rect(MARGIN, top - h, CONTENT_W, h, fill, Some(GRID));
            for (c, cell) in cells.iter().enumerate() {
                let x = MARGIN + c as f32 * col_w;
                if c > 0 {
                    p.line((x, top), (x, top - h), GRID, 0.6);
                }
                for (i, line) in cell.iter().enumerate() {
                    let y = top - 4.0 - (i as f32 + 1.0) * leading + size * 0.3;
                    p.text(x + 5.0, y, size, bold, INK, line);
                }
            }
            p.y = top - h;
        };
        let header_h = header.iter().map(Vec::len).max().unwrap_or(1) as f32 * leading + 8.0;
        self.ensure(header_h * 2.0);
        draw_row(self, &header, true, Some(ACCENT_SOFT));
        for (r, row) in block.rows.iter().enumerate() {
            let cells = wrap_row(self, row, false);
            let h = cells.iter().map(Vec::len).max().unwrap_or(1) as f32 * leading + 8.0;
            if self.y - h < BOTTOM {
                self.new_page();
                draw_row(self, &header, true, Some(ACCENT_SOFT));
            }
            let fill = (r % 2 == 1).then_some(ZEBRA);
            draw_row(self, &cells, false, fill.or(Some(WHITE)));
        }
        self.y -= 4.0;
    }

    fn chart(&mut self, block: &Block) {
        let title = if block.unit.is_empty() {
            plain(&block.title)
        } else {
            format!("{} ({})", plain(&block.title), plain(&block.unit))
        };
        self.caption(&title, ACCENT);
        let size = 9.5;
        let label_w = block
            .labels
            .iter()
            .map(|l| self.width(&plain(l), size, false))
            .fold(0.0_f32, f32::max)
            .min(CONTENT_W * 0.32)
            + 8.0;
        let value_w = 54.0;
        let bar_area = CONTENT_W - label_w - value_w;
        let max = block.values.iter().copied().fold(0.0_f64, f64::max);
        let row_h = 18.0;
        self.ensure(row_h * block.labels.len() as f32 + 10.0);
        let x0 = MARGIN + label_w;
        let top = self.y;
        for (label, value) in block.labels.iter().zip(&block.values) {
            self.ensure(row_h);
            self.y -= row_h;
            let mut text = plain(label);
            while self.width(&text, size, false) > label_w - 8.0 && text.chars().count() > 1 {
                text.pop();
            }
            self.text(MARGIN, self.y + 5.0, size, false, INK, &text);
            let w = if max > 0.0 {
                (value / max) as f32 * bar_area
            } else {
                0.0
            };
            self.rect(x0, self.y + 2.5, w.max(1.0), 12.0, Some(ACCENT), None);
            self.text(
                x0 + w + 5.0,
                self.y + 5.0,
                size,
                true,
                MUTED,
                &format_value(*value),
            );
        }
        if self.y < top {
            self.line((x0, top), (x0, self.y), GRID, 0.8);
        }
        self.y -= 6.0;
    }

    fn flow(&mut self, block: &Block) {
        self.caption(&plain(&block.title), ACCENT);
        let size = 10.5;
        let leading = size * 1.38;
        let box_x = MARGIN + 24.0;
        let box_w = CONTENT_W - 48.0;
        for (idx, step) in block.items.iter().enumerate() {
            let lines = self.wrap(&plain(step), size, false, box_w - 44.0);
            let h = lines.len() as f32 * leading + 12.0;
            self.ensure(h + 22.0);
            let top = self.y;
            self.rect(box_x, top - h, box_w, h, Some(ACCENT_SOFT), Some(ACCENT));
            self.rect(box_x, top - h, 26.0, h, Some(ACCENT), None);
            let num = format!("{}", idx + 1);
            let nw = self.width(&num, 11.0, true);
            self.text(
                box_x + 13.0 - nw / 2.0,
                top - h / 2.0 - 4.0,
                11.0,
                true,
                WHITE,
                &num,
            );
            for (i, line) in lines.iter().enumerate() {
                let y = top - 6.0 - (i as f32 + 1.0) * leading + size * 0.3;
                self.text(box_x + 36.0, y, size, false, INK, line);
            }
            self.y = top - h;
            if idx + 1 < block.items.len() {
                let x = box_x + box_w / 2.0;
                self.arrow_down(x, self.y, self.y - 16.0, ACCENT);
                self.y -= 16.0;
            }
        }
        self.y -= 6.0;
    }

    fn tree(&mut self, block: &Block) {
        self.ensure(70.0);
        self.y -= 8.0;
        let root = plain(&block.title);
        let root_w = (self.width(&root, 11.5, true) + 20.0).min(CONTENT_W);
        let root_h = 22.0;
        self.rect(MARGIN, self.y - root_h, root_w, root_h, Some(ACCENT), None);
        self.text(MARGIN + 10.0, self.y - 15.5, 11.5, true, WHITE, &root);
        self.y -= root_h;
        let trunk_x = MARGIN + 14.0;
        let size = 10.0;
        let leading = size * 1.38;
        for (branch, children) in block.branches() {
            let branch = plain(&branch);
            let kids = children
                .iter()
                .map(|c| plain(c))
                .collect::<Vec<_>>()
                .join("  ·  ");
            let label_w = (self.width(&branch, size, true) + 16.0).min(CONTENT_W * 0.4);
            let kid_x = trunk_x + 20.0 + label_w + 10.0;
            let kid_lines = if kids.is_empty() {
                Vec::new()
            } else {
                self.wrap(&kids, size, false, MARGIN + CONTENT_W - kid_x)
            };
            let h = (kid_lines.len().max(1) as f32 * leading + 8.0).max(20.0);
            self.ensure(h + 8.0);
            let top = self.y - 8.0;
            let mid = top - h / 2.0;
            self.line((trunk_x, self.y), (trunk_x, mid), GRID, 1.2);
            self.line((trunk_x, mid), (trunk_x + 20.0, mid), GRID, 1.2);
            self.rect(
                trunk_x + 20.0,
                top - h,
                label_w,
                h,
                Some(ACCENT_SOFT),
                Some(ACCENT),
            );
            self.text(trunk_x + 28.0, mid - 3.5, size, true, ACCENT, &branch);
            for (i, line) in kid_lines.iter().enumerate() {
                let y = top - 4.0 - (i as f32 + 1.0) * leading + size * 0.3;
                self.text(kid_x, y, size, false, INK, line);
            }
            self.y = top - h;
        }
        self.y -= 6.0;
    }
}

fn utf16_hex(ch: char) -> String {
    let mut buf = [0u16; 2];
    ch.encode_utf16(&mut buf)
        .iter()
        .map(|u| format!("{u:04X}"))
        .collect()
}

fn to_unicode_cmap(font: &Font) -> Vec<u8> {
    let mut s = String::from(
        "/CIDInit /ProcSet findresource begin\n12 dict begin\nbegincmap\n\
         /CIDSystemInfo << /Registry (Adobe) /Ordering (UCS) /Supplement 0 >> def\n\
         /CMapName /Adobe-Identity-UCS def\n/CMapType 2 def\n\
         1 begincodespacerange\n<0000> <FFFF>\nendcodespacerange\n",
    );
    let entries: Vec<(&u16, &char)> = font.used.iter().collect();
    for chunk in entries.chunks(100) {
        s.push_str(&format!("{} beginbfchar\n", chunk.len()));
        for (gid, ch) in chunk {
            s.push_str(&format!("<{gid:04X}> <{}>\n", utf16_hex(**ch)));
        }
        s.push_str("endbfchar\n");
    }
    s.push_str("endcmap\nCMapName currentdict /CMap defineresource pop\nend\nend\n");
    s.into_bytes()
}

fn embed_font(doc: &mut Document, font: &Font, name: &str) -> ObjectId {
    let mut file = Stream::new(
        dictionary! { "Length1" => font.bytes.len() as i64 },
        font.bytes.to_vec(),
    );
    let _ = file.compress();
    let file_id = doc.add_object(file);
    let bbox = font.face.global_bounding_box();
    let ascent = font.scaled(font.face.ascender());
    let descriptor = dictionary! {
        "Type" => "FontDescriptor",
        "FontName" => Object::Name(name.as_bytes().to_vec()),
        "Flags" => 32,
        "FontBBox" => vec![
            font.scaled(bbox.x_min).into(),
            font.scaled(bbox.y_min).into(),
            font.scaled(bbox.x_max).into(),
            font.scaled(bbox.y_max).into(),
        ],
        "ItalicAngle" => 0,
        "Ascent" => ascent,
        "Descent" => font.scaled(font.face.descender()),
        "CapHeight" => font.face.capital_height().map_or(ascent, |v| font.scaled(v)),
        "StemV" => 80,
        "FontFile2" => file_id,
    };
    let descriptor_id = doc.add_object(descriptor);
    let mut widths: Vec<Object> = Vec::new();
    for gid in font.used.keys() {
        let w = (font.advance(*gid) * 1000.0 / font.upem).round() as i64;
        widths.push(i64::from(*gid).into());
        widths.push(vec![Object::Integer(w)].into());
    }
    let cid_font = dictionary! {
        "Type" => "Font",
        "Subtype" => "CIDFontType2",
        "BaseFont" => Object::Name(name.as_bytes().to_vec()),
        "CIDSystemInfo" => dictionary! {
            "Registry" => Object::string_literal("Adobe"),
            "Ordering" => Object::string_literal("Identity"),
            "Supplement" => 0,
        },
        "FontDescriptor" => descriptor_id,
        "DW" => 1000,
        "W" => widths,
        "CIDToGIDMap" => "Identity",
    };
    let cid_id = doc.add_object(cid_font);
    let mut cmap = Stream::new(Dictionary::new(), to_unicode_cmap(font));
    let _ = cmap.compress();
    let cmap_id = doc.add_object(cmap);
    doc.add_object(dictionary! {
        "Type" => "Font",
        "Subtype" => "Type0",
        "BaseFont" => Object::Name(name.as_bytes().to_vec()),
        "Encoding" => "Identity-H",
        "DescendantFonts" => vec![cid_id.into()],
        "ToUnicode" => cmap_id,
    })
}

fn pdf_text_string(text: &str) -> Object {
    let mut bytes = vec![0xFE, 0xFF];
    for unit in text.encode_utf16() {
        bytes.extend_from_slice(&unit.to_be_bytes());
    }
    Object::String(bytes, StringFormat::Hexadecimal)
}

/// Şematik notu A4 PDF baytlarına çevirir. Uygun yazı tipi yoksa hata döner.
pub fn render(notes: &Notes, topic: &str, lang: Lang) -> crate::Result<Vec<u8>> {
    let (regular_bytes, bold_bytes) = find_fonts().ok_or_else(|| {
        crate::invalid(lang.pick(
            "PDF için uygun TrueType yazı tipi bulunamadı (STUDIA_PDF_FONT ile .ttf yolu verin).",
            "No suitable TrueType font found for PDF (set STUDIA_PDF_FONT to a .ttf path).",
        ))
    })?;
    render_with_fonts(notes, topic, lang, &regular_bytes, bold_bytes.as_deref())
}

fn render_with_fonts(
    notes: &Notes,
    topic: &str,
    lang: Lang,
    regular: &[u8],
    bold: Option<&[u8]>,
) -> crate::Result<Vec<u8>> {
    let regular = Font::new(regular).ok_or_else(|| crate::invalid("font parse failed"))?;
    let bold = bold.and_then(Font::new);
    let mut p = Painter {
        regular,
        bold,
        pages: Vec::new(),
        ops: Vec::new(),
        y: PAGE_H - MARGIN,
    };
    let title = if notes.title.is_empty() {
        topic.to_string()
    } else {
        plain(&notes.title)
    };
    p.paragraph(MARGIN, CONTENT_W, 20.0, true, INK, &title);
    let subtitle = format!(
        "{} · {}{}",
        lang.pick("Şematik Ders Notu", "Schematic Lesson Notes"),
        chrono::Local::now().format("%d.%m.%Y"),
        if topic.is_empty() || topic == title {
            String::new()
        } else {
            format!(" · {}", plain(topic))
        }
    );
    p.y -= 2.0;
    p.paragraph(MARGIN, CONTENT_W, 9.5, false, MUTED, &subtitle);
    p.y -= 6.0;
    p.line((MARGIN, p.y), (MARGIN + CONTENT_W, p.y), ACCENT, 2.0);
    p.y -= 6.0;
    for block in &notes.blocks {
        let Some(kind) = block.kind() else { continue };
        match kind {
            Kind::Section => p.section(block),
            Kind::Key | Kind::Formula | Kind::Tip | Kind::Warning => p.callout(kind, block, lang),
            Kind::Table => p.table(block),
            Kind::Chart => p.chart(block),
            Kind::Flow => p.flow(block),
            Kind::Tree => p.tree(block),
        }
    }
    p.new_page();
    let mut pages = std::mem::take(&mut p.pages);
    pages.retain(|ops| !ops.is_empty());
    let total = pages.len();
    let footer_title: String = title.chars().take(70).collect();
    let mut finished = Vec::with_capacity(total);
    for (i, ops) in pages.into_iter().enumerate() {
        p.ops = ops;
        let label = format!("{}/{}", i + 1, total);
        let w = p.width(&label, 8.5, false);
        p.line(
            (MARGIN, MARGIN - 2.0),
            (MARGIN + CONTENT_W, MARGIN - 2.0),
            GRID,
            0.5,
        );
        p.text(MARGIN, MARGIN - 14.0, 8.5, false, MUTED, &footer_title);
        p.text(
            MARGIN + CONTENT_W - w,
            MARGIN - 14.0,
            8.5,
            false,
            MUTED,
            &label,
        );
        finished.push(std::mem::take(&mut p.ops));
    }

    let mut doc = Document::with_version("1.7");
    let pages_id = doc.new_object_id();
    let mut fonts = Dictionary::new();
    fonts.set("F1", embed_font(&mut doc, &p.regular, "StudiaSans-Regular"));
    if let Some(bold) = &p.bold {
        fonts.set("F2", embed_font(&mut doc, bold, "StudiaSans-Bold"));
    }
    let resources_id = doc.add_object(dictionary! { "Font" => fonts });
    let mut kids = Vec::new();
    for ops in finished {
        let content = Content { operations: ops };
        let mut stream = Stream::new(Dictionary::new(), content.encode()?);
        let _ = stream.compress();
        let content_id = doc.add_object(stream);
        let page_id = doc.add_object(dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "Contents" => content_id,
        });
        kids.push(page_id.into());
    }
    let count = kids.len() as i64;
    doc.objects.insert(
        pages_id,
        Object::Dictionary(dictionary! {
            "Type" => "Pages",
            "Kids" => kids,
            "Count" => count,
            "Resources" => resources_id,
            "MediaBox" => vec![0.into(), 0.into(), Object::Real(PAGE_W), Object::Real(PAGE_H)],
        }),
    );
    let catalog_id = doc.add_object(dictionary! {
        "Type" => "Catalog",
        "Pages" => pages_id,
    });
    let info_id = doc.add_object(dictionary! {
        "Title" => pdf_text_string(&title),
        "Producer" => Object::string_literal("Studia"),
    });
    doc.trailer.set("Root", catalog_id);
    doc.trailer.set("Info", info_id);
    let mut out = Vec::new();
    doc.save_to(&mut out)?;
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_turns_latex_and_markdown_into_text() {
        assert_eq!(plain("**Kalın** $\\Delta U = Q - W$"), "Kalın ΔU = Q - W");
        assert_eq!(plain("$\\frac{a}{b} \\le x^2$"), "(a)/(b) ≤ x²");
    }

    #[test]
    fn pdf_round_trips_through_lopdf_when_a_system_font_exists() {
        let Some((regular, bold)) = find_fonts() else {
            eprintln!("no system TrueType font; skipping PDF render test");
            return;
        };
        let notes = super::super::sanitize(super::super::sample()).unwrap();
        let bytes =
            render_with_fonts(&notes, "Termodinamik", Lang::Tr, &regular, bold.as_deref()).unwrap();
        assert!(bytes.starts_with(b"%PDF-1.7"));
        let doc = Document::load_mem(&bytes).unwrap();
        assert!(!doc.get_pages().is_empty());
        let text = doc.extract_text(&[1]).unwrap_or_default();
        assert!(text.contains("Termodinamik"), "extracted: {text}");
    }
}
