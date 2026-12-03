use crate::gui::math::{self, MathNode};
use gpui_kit::component::text::{
    InlineElement, InlineRenderContext, MarkdownExtensions, MarkdownNode, MarkdownParseContext,
    MarkdownPlugin, TextView, TextViewState, markdown_ast,
};
use gpui_kit::component::{ActiveTheme as _, StyledExt as _, h_flex};
use gpui_kit::{
    App, AppContext as _, ElementId, Entity, IntoElement, ParentElement as _, Styled as _, Window,
    div, px,
};
use std::hash::{DefaultHasher, Hash, Hasher};
use std::sync::OnceLock;

const CLOZE_BLANK_PREFIX: &str = "\u{E000}B:";
const CLOZE_REVEAL_PREFIX: &str = "\u{E000}R:";

fn hash_text(text: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    text.hash(&mut hasher);
    hasher.finish()
}

struct InlineMathPlugin;

impl MarkdownPlugin for InlineMathPlugin {
    fn name(&self) -> &str {
        "studia-inline-math"
    }

    fn parse(
        &self,
        node: &markdown_ast::Node,
        _cx: &MarkdownParseContext<'_>,
    ) -> Option<MarkdownNode> {
        let markdown_ast::Node::InlineMath(math) = node else {
            return None;
        };
        if !math::looks_like_math(&math.value) {
            return None;
        }
        let parsed = math::parse_math(&math.value);
        let plain = math::math_to_plain_text(&math.value);
        Some(
            MarkdownNode::new(self.name(), parsed)
                .text(plain)
                .markdown(format!("${}$", math.value)),
        )
    }

    fn render_inline(
        &self,
        node: &MarkdownNode,
        context: &InlineRenderContext,
        _window: &mut Window,
        _cx: &mut App,
    ) -> Option<InlineElement> {
        let parsed = node.data::<Vec<MathNode>>()?;
        let color = context.text_style().color;
        let el = math::render_inline_math(parsed, context.font_size(), color);
        Some(InlineElement::new(el))
    }
}

struct BlockMathPlugin;

impl MarkdownPlugin for BlockMathPlugin {
    fn is_block(&self) -> bool {
        true
    }

    fn name(&self) -> &str {
        "studia-block-math"
    }

    fn parse(
        &self,
        node: &markdown_ast::Node,
        _cx: &MarkdownParseContext<'_>,
    ) -> Option<MarkdownNode> {
        let markdown_ast::Node::Math(math) = node else {
            return None;
        };
        let parsed = math::parse_math(&math.value);
        let plain = math::math_to_plain_text(&math.value);
        Some(
            MarkdownNode::new(self.name(), parsed)
                .text(plain)
                .markdown(format!("$$\n{}\n$$", math.value)),
        )
    }

    fn render(&self, node: &MarkdownNode, _window: &mut Window, cx: &mut App) -> impl IntoElement {
        if let Some(parsed) = node.data::<Vec<MathNode>>() {
            math::render_block_math(parsed, cx)
        } else {
            div().child(node.as_text().to_string()).into_any_element()
        }
    }
}

#[derive(Clone, Debug)]
enum ClozeSegment {
    Text(String),
    Math(Vec<MathNode>),
}

#[derive(Clone, Debug)]
enum ClozePayload {
    Blank { hint: Option<String> },
    Revealed { segments: Vec<ClozeSegment> },
}

fn parse_cloze_segments(answer: &str) -> Vec<ClozeSegment> {
    let mut segments = Vec::new();
    let mut rest = answer;
    while let Some(open) = rest.find('$') {
        let after_open = &rest[open + 1..];
        let Some(close) = after_open.find('$') else {
            break;
        };
        let candidate = &after_open[..close];
        if candidate.is_empty() || !math::looks_like_math(candidate) {
            // Keep literal dollar sign and move forward.
            segments.push(ClozeSegment::Text(rest[..open + 1].to_string()));
            rest = after_open;
            continue;
        }
        if open > 0 {
            segments.push(ClozeSegment::Text(rest[..open].to_string()));
        }
        segments.push(ClozeSegment::Math(math::parse_math(candidate)));
        rest = &after_open[close + 1..];
    }
    if !rest.is_empty() {
        segments.push(ClozeSegment::Text(rest.to_string()));
    }
    if segments.is_empty() {
        segments.push(ClozeSegment::Text(answer.to_string()));
    }
    segments
}

struct ClozePillPlugin;

impl MarkdownPlugin for ClozePillPlugin {
    fn name(&self) -> &str {
        "studia-cloze-pill"
    }

    fn parse(
        &self,
        node: &markdown_ast::Node,
        _cx: &MarkdownParseContext<'_>,
    ) -> Option<MarkdownNode> {
        let markdown_ast::Node::InlineCode(code) = node else {
            return None;
        };
        if let Some(hint_raw) = code.value.strip_prefix(CLOZE_BLANK_PREFIX) {
            let hint_trimmed = hint_raw.trim();
            let hint = (!hint_trimmed.is_empty()).then(|| hint_trimmed.to_string());
            let plain = match &hint {
                Some(h) => format!("[ {h} ··· ]"),
                None => "[ ··· ]".to_string(),
            };
            return Some(MarkdownNode::new(self.name(), ClozePayload::Blank { hint }).text(plain));
        }
        if let Some(answer_raw) = code.value.strip_prefix(CLOZE_REVEAL_PREFIX) {
            let answer = answer_raw.trim();
            let segments = parse_cloze_segments(answer);
            let plain = answer.to_string();
            return Some(
                MarkdownNode::new(self.name(), ClozePayload::Revealed { segments }).text(plain),
            );
        }
        None
    }

    fn render_inline(
        &self,
        node: &MarkdownNode,
        context: &InlineRenderContext,
        _window: &mut Window,
        cx: &mut App,
    ) -> Option<InlineElement> {
        let payload = node.data::<ClozePayload>()?;
        let font_size = context.font_size();
        let size_f32: f32 = font_size.into();
        let line_h = px((size_f32 * 1.22).max(12.0));
        let dark = cx.theme().is_dark();

        let pill = match payload {
            ClozePayload::Blank { hint } => {
                let tint = cx.theme().primary;
                let ink = if dark { cx.theme().link } else { tint };
                let label = match hint {
                    Some(h) => format!("[ {h} ··· ]"),
                    None => "[ ··· ]".to_string(),
                };
                div()
                    .px(px(7.0))
                    .py(px(1.0))
                    .mx(px(1.5))
                    .rounded(px(6.0))
                    .bg(tint.opacity(if dark { 0.20 } else { 0.11 }))
                    .border_1()
                    .border_color(tint.opacity(if dark { 0.48 } else { 0.34 }))
                    .text_size(font_size)
                    .line_height(line_h)
                    .font_semibold()
                    .text_color(ink)
                    .child(label)
                    .into_any_element()
            }
            ClozePayload::Revealed { segments } => {
                let tint = cx.theme().success;
                let ink = if dark {
                    cx.theme().green_light
                } else {
                    cx.theme().success
                };
                h_flex()
                    .items_center()
                    .px(px(7.0))
                    .py(px(1.0))
                    .mx(px(1.5))
                    .rounded(px(6.0))
                    .bg(tint.opacity(if dark { 0.18 } else { 0.11 }))
                    .border_1()
                    .border_color(tint.opacity(if dark { 0.46 } else { 0.34 }))
                    .text_size(font_size)
                    .line_height(line_h)
                    .font_semibold()
                    .text_color(ink)
                    .children(segments.iter().map(|seg| {
                        match seg {
                            ClozeSegment::Text(s) => div()
                                .text_size(font_size)
                                .line_height(line_h)
                                .font_semibold()
                                .text_color(ink)
                                .child(s.clone())
                                .into_any_element(),
                            ClozeSegment::Math(nodes) => {
                                math::render_inline_math(nodes, font_size, ink)
                            }
                        }
                    }))
                    .into_any_element()
            }
        };

        Some(InlineElement::new(pill))
    }
}

/// Shared Studia Markdown extension registry (inline math, block math, and Anki cloze pills).
/// Cached once via `OnceLock` so its revision stays constant across frames.
pub fn studia_markdown_extensions() -> MarkdownExtensions {
    static EXT: OnceLock<MarkdownExtensions> = OnceLock::new();
    EXT.get_or_init(|| {
        MarkdownExtensions::default()
            .plugin(InlineMathPlugin)
            .plugin(BlockMathPlugin)
            .plugin(ClozePillPlugin)
    })
    .clone()
}

/// Strips surrounding `[...]` brackets from a flashcard `context_prefix` (e.g.
/// `"[YDS - Connectors]"` -> `"YDS - Connectors"`) for display as a clean UI badge.
pub fn clean_context_prefix(raw: &str) -> String {
    let trimmed = raw.trim();
    let stripped = trimmed
        .strip_prefix('[')
        .and_then(|s| s.strip_suffix(']'))
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(trimmed);
    stripped.to_string()
}

/// Converts Anki cloze markup (`{{c1::answer}}` or `{{c1::answer::hint}}`) into
/// private-sentinel inline-code spans rendered by [`ClozePillPlugin`].
pub fn encode_cloze_for_markdown(text: &str, reveal: bool) -> String {
    if !text.contains("{{") {
        return text.to_string();
    }
    let mut out = String::with_capacity(text.len() + 16);
    let mut rest = text;

    while let Some(start) = rest.find("{{") {
        out.push_str(&rest[..start]);
        let after_open = &rest[start + 2..];
        let Some(end) = find_cloze_close(after_open) else {
            out.push_str(&rest[start..]);
            return out;
        };
        let inner = &after_open[..end];
        let body = strip_cloze_index(inner);
        let (answer, hint) = body
            .split_once("::")
            .map(|(a, h)| (a.trim(), h.trim()))
            .unwrap_or((body.trim(), ""));

        let payload = if reveal {
            format!("{CLOZE_REVEAL_PREFIX}{answer}")
        } else {
            format!("{CLOZE_BLANK_PREFIX}{hint}")
        };
        push_inline_code_span(&mut out, &payload);
        rest = &after_open[end + 2..];
    }

    out.push_str(rest);
    out
}

/// Finds the matching `}}` for an Anki cloze while respecting nested single `{...}` braces
/// (e.g. `{{c1::$h_{fg} = 0$}}` or `{{c1::$\frac{a}{b}$}}`).
fn find_cloze_close(s: &str) -> Option<usize> {
    let bytes = s.as_bytes();
    let mut depth = 0usize;
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'{' {
            depth += 1;
            i += 1;
        } else if bytes[i] == b'}' {
            if depth > 0 {
                depth -= 1;
                i += 1;
            } else if i + 1 < bytes.len() && bytes[i + 1] == b'}' {
                return Some(i);
            } else {
                i += 1;
            }
        } else {
            i += 1;
        }
    }
    None
}

fn strip_cloze_index(inner: &str) -> &str {
    if let Some((prefix, rest)) = inner.split_once("::") {
        let p = prefix.trim();
        if p.len() >= 2
            && matches!(p.as_bytes()[0], b'c' | b'C')
            && p[1..].bytes().all(|b| b.is_ascii_digit())
        {
            return rest;
        }
    }
    inner
}

fn push_inline_code_span(out: &mut String, payload: &str) {
    let max_run = payload.split(|c| c != '`').map(str::len).max().unwrap_or(0);
    let ticks = max_run + 1;
    let pad = payload.starts_with('`') || payload.ends_with('`');
    for _ in 0..ticks {
        out.push('`');
    }
    if pad {
        out.push(' ');
    }
    out.push_str(payload);
    if pad {
        out.push(' ');
    }
    for _ in 0..ticks {
        out.push('`');
    }
}

/// Renders a Markdown string with Studia's math & cloze plugins without needing a
/// dedicated `CachedMarkdown` field (ideal for dynamic lists like quiz choices or chat turns).
pub fn render_markdown_view(id: impl Into<ElementId>, text: &str, selectable: bool) -> TextView {
    let normalized = math::preprocess_math_delimiters(text);
    TextView::markdown(id, normalized)
        .markdown_extensions(studia_markdown_extensions())
        .selectable(selectable)
}

/// Caches a parsed `TextViewState` so 100ms background poll ticks never
/// re-parse unchanged Markdown content.
pub struct CachedMarkdown {
    hash: u64,
    len: usize,
    state: Entity<TextViewState>,
}

impl CachedMarkdown {
    pub fn new(initial: &str, cx: &mut App) -> Self {
        let normalized = math::preprocess_math_delimiters(initial);
        Self {
            hash: hash_text(&normalized),
            len: normalized.len(),
            state: cx.new(|cx| TextViewState::markdown(&normalized, cx)),
        }
    }

    pub fn sync(&mut self, text: &str, cx: &mut App) {
        let normalized = math::preprocess_math_delimiters(text);
        let next_hash = hash_text(&normalized);
        if next_hash == self.hash && normalized.len() == self.len {
            return;
        }
        self.hash = next_hash;
        self.len = normalized.len();
        self.state = cx.new(|cx| TextViewState::markdown(&normalized, cx));
    }

    pub fn view(&self) -> TextView {
        TextView::new(&self.state)
            .markdown_extensions(studia_markdown_extensions())
            .selectable(true)
    }

    pub fn render_text(&mut self, text: &str, cx: &mut App) -> TextView {
        self.sync(text, cx);
        self.view()
    }

    #[cfg(test)]
    pub fn rendered_text(&self, cx: &App) -> String {
        self.state.read(cx).rendered_text().as_str().to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clean_context_prefix_strips_outer_brackets() {
        assert_eq!(
            clean_context_prefix("[YDS - Connectors]"),
            "YDS - Connectors"
        );
        assert_eq!(clean_context_prefix("  [Termodinamik]  "), "Termodinamik");
        assert_eq!(clean_context_prefix("Academic Verb"), "Academic Verb");
        assert_eq!(clean_context_prefix("[]"), "[]");
    }

    #[test]
    fn encode_cloze_handles_plain_hints_and_nested_latex_braces() {
        let raw = "{{c1::Although}} introduces a finite clause.";
        assert_eq!(
            encode_cloze_for_markdown(raw, false),
            format!("`{CLOZE_BLANK_PREFIX}` introduces a finite clause.")
        );
        assert_eq!(
            encode_cloze_for_markdown(raw, true),
            format!("`{CLOZE_REVEAL_PREFIX}Although` introduces a finite clause.")
        );

        let with_hint = "The {{c1::mitochondria::organelle}} produces {{c2::ATP}}.";
        assert_eq!(
            encode_cloze_for_markdown(with_hint, false),
            format!("The `{CLOZE_BLANK_PREFIX}organelle` produces `{CLOZE_BLANK_PREFIX}`.")
        );

        let with_math = "Kritik noktada {{c1::$h_{fg} = 0$}} olur.";
        assert_eq!(
            encode_cloze_for_markdown(with_math, true),
            format!("Kritik noktada `{CLOZE_REVEAL_PREFIX}$h_{{fg}} = 0$` olur.")
        );
    }
}
