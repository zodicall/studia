//! Ders anlatımının şematik defter görünümü (GUI): kutular, tablo, çubuk grafik, akış ve
//! kavram haritası yerel bileşenlerle çizilir.

use super::{soft_pill, subtle_card};
use crate::gui::markdown::render_markdown_view;
use crate::i18n::Lang;
use crate::notes::{Block, Kind, Notes, format_value};
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::{
    ActiveTheme as _, Icon, Sizable as _, StyledExt as _, chart::BarChart, h_flex, v_flex,
};
use gpui_kit::{
    AnyElement, App, Corners, Hsla, IntoElement, ParentElement as _, Styled as _, div,
    linear_color_stop, prelude::FluentBuilder as _, px,
};

#[derive(Clone)]
struct Bar {
    label: String,
    value: f64,
}

fn heading(icon: LucideIcon, title: &str, tint: Hsla, cx: &App) -> AnyElement {
    h_flex()
        .items_center()
        .gap_2()
        .child(Icon::new(icon).small().text_color(tint))
        .child(
            div()
                .text_sm()
                .font_semibold()
                .text_color(cx.theme().foreground)
                .child(title.to_string()),
        )
        .into_any_element()
}

fn md(id: usize, sub: usize, text: &str) -> AnyElement {
    render_markdown_view(("notes-md", id * 64 + sub), text, true).into_any_element()
}

fn callout_style(kind: Kind, cx: &App) -> (LucideIcon, Hsla) {
    match kind {
        Kind::Formula => (LucideIcon::Sigma, cx.theme().primary),
        Kind::Tip => (LucideIcon::Lightbulb, cx.theme().success),
        Kind::Warning => (LucideIcon::TriangleAlert, cx.theme().warning),
        _ => (LucideIcon::KeyRound, cx.theme().info),
    }
}

fn section(idx: usize, block: &Block, cx: &App) -> AnyElement {
    v_flex()
        .gap_1p5()
        .child(
            div()
                .pb_1()
                .border_b_1()
                .border_color(cx.theme().primary.opacity(0.25))
                .text_base()
                .font_bold()
                .text_color(cx.theme().primary)
                .child(block.title.clone()),
        )
        .when(!block.text.is_empty(), |c| c.child(md(idx, 0, &block.text)))
        .children(block.items.iter().enumerate().map(|(i, item)| {
            h_flex()
                .items_start()
                .gap_2()
                .child(
                    div()
                        .mt(px(7.))
                        .size(px(6.))
                        .flex_shrink_0()
                        .rounded_full()
                        .bg(cx.theme().primary),
                )
                .child(div().flex_1().min_w_0().child(md(idx, i + 1, item)))
        }))
        .into_any_element()
}

fn callout(idx: usize, kind: Kind, block: &Block, lang: Lang, cx: &App) -> AnyElement {
    let (icon, tint) = callout_style(kind, cx);
    let head = if block.title.is_empty() {
        kind.label(lang).to_string()
    } else {
        format!("{} · {}", kind.label(lang), block.title)
    };
    let dark = cx.theme().is_dark();
    h_flex()
        .items_stretch()
        .rounded(cx.theme().radius)
        .overflow_hidden()
        .bg(tint.opacity(if dark { 0.12 } else { 0.08 }))
        .child(div().w(px(4.)).flex_shrink_0().bg(tint))
        .child(
            v_flex()
                .flex_1()
                .min_w_0()
                .gap_1()
                .px_3()
                .py_2()
                .child(
                    h_flex()
                        .items_center()
                        .gap_1p5()
                        .child(Icon::new(icon).small().text_color(tint))
                        .child(div().text_sm().font_semibold().text_color(tint).child(head)),
                )
                .when(!block.text.is_empty(), |c| c.child(md(idx, 0, &block.text)))
                .children(
                    block
                        .items
                        .iter()
                        .enumerate()
                        .map(|(i, item)| md(idx, i + 1, &format!("- {item}"))),
                ),
        )
        .into_any_element()
}

fn table(block: &Block, cx: &App) -> AnyElement {
    let border = cx.theme().border;
    let row = |cells: &[String], header: bool, zebra: bool| {
        h_flex()
            .w_full()
            .items_stretch()
            .when(header, |r| r.bg(cx.theme().primary.opacity(0.1)))
            .when(zebra, |r| r.bg(cx.theme().muted.opacity(0.4)))
            .children(cells.iter().enumerate().map(|(c, cell)| {
                div()
                    .flex_1()
                    .min_w_0()
                    .px_2()
                    .py_1p5()
                    .when(c > 0, |d| d.border_l_1().border_color(border))
                    .text_sm()
                    .when(header, |d| d.font_semibold())
                    .text_color(cx.theme().foreground)
                    .child(cell.clone())
            }))
    };
    v_flex()
        .gap_1p5()
        .when(!block.title.is_empty(), |c| {
            c.child(heading(
                LucideIcon::Table,
                &block.title,
                cx.theme().primary,
                cx,
            ))
        })
        .child(
            v_flex()
                .w_full()
                .border_1()
                .border_color(border)
                .rounded(cx.theme().radius)
                .overflow_hidden()
                .child(row(&block.headers, true, false))
                .children(block.rows.iter().enumerate().map(|(r, cells)| {
                    row(cells, false, r % 2 == 1)
                        .border_t_1()
                        .border_color(border)
                })),
        )
        .into_any_element()
}

fn chart(idx: usize, block: &Block, cx: &App) -> AnyElement {
    let title = if block.unit.is_empty() {
        block.title.clone()
    } else {
        format!("{} ({})", block.title, block.unit)
    };
    let bars: Vec<Bar> = block
        .labels
        .iter()
        .zip(&block.values)
        .map(|(label, value)| Bar {
            label: label.clone(),
            value: *value,
        })
        .collect();
    let primary = cx.theme().primary;
    v_flex()
        .gap_1p5()
        .child(heading(LucideIcon::ChartColumn, &title, primary, cx))
        .child(
            div().h(px(220.)).w_full().child(
                BarChart::new(bars)
                    .id(("notes-chart", idx))
                    .band(|b| b.label.clone())
                    .value(|b| b.value)
                    .label(|b| format_value(b.value))
                    .fill_gradient(move |_, _, _| {
                        [
                            linear_color_stop(primary.opacity(0.4), 0.0),
                            linear_color_stop(primary, 1.0),
                        ]
                    })
                    .corner_radii(Corners::all(px(5.)))
                    .grid(true),
            ),
        )
        .into_any_element()
}

fn flow(block: &Block, cx: &App) -> AnyElement {
    let primary = cx.theme().primary;
    let count = block.items.len();
    v_flex()
        .gap_1()
        .when(!block.title.is_empty(), |c| {
            c.child(heading(LucideIcon::Workflow, &block.title, primary, cx))
        })
        .children(block.items.iter().enumerate().map(|(i, step)| {
            v_flex()
                .items_center()
                .gap_1()
                .child(
                    h_flex()
                        .w_full()
                        .items_stretch()
                        .rounded(cx.theme().radius)
                        .overflow_hidden()
                        .border_1()
                        .border_color(primary.opacity(0.45))
                        .bg(primary.opacity(0.07))
                        .child(
                            div()
                                .w(px(30.))
                                .flex_shrink_0()
                                .flex()
                                .items_center()
                                .justify_center()
                                .bg(primary)
                                .text_sm()
                                .font_bold()
                                .text_color(cx.theme().primary_foreground)
                                .child(format!("{}", i + 1)),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .px_3()
                                .py_2()
                                .text_sm()
                                .text_color(cx.theme().foreground)
                                .child(step.clone()),
                        ),
                )
                .when(i + 1 < count, |c| {
                    c.child(Icon::new(LucideIcon::ArrowDown).small().text_color(primary))
                })
        }))
        .into_any_element()
}

fn tree(block: &Block, cx: &App) -> AnyElement {
    let primary = cx.theme().primary;
    v_flex()
        .gap_2()
        .child(
            h_flex().child(
                div()
                    .px_3()
                    .py_1p5()
                    .rounded(cx.theme().radius)
                    .bg(primary)
                    .text_sm()
                    .font_bold()
                    .text_color(cx.theme().primary_foreground)
                    .child(block.title.clone()),
            ),
        )
        .child(
            v_flex()
                .ml_3()
                .pl_4()
                .gap_2()
                .border_l_2()
                .border_color(primary.opacity(0.35))
                .children(block.branches().into_iter().map(|(branch, children)| {
                    h_flex()
                        .items_start()
                        .flex_wrap()
                        .gap_1p5()
                        .child(
                            div()
                                .px_2()
                                .py_0p5()
                                .rounded(cx.theme().radius)
                                .border_1()
                                .border_color(primary.opacity(0.5))
                                .bg(primary.opacity(0.1))
                                .text_sm()
                                .font_semibold()
                                .text_color(primary)
                                .child(branch),
                        )
                        .children(
                            children
                                .into_iter()
                                .map(|child| soft_pill(child, cx.theme().muted_foreground, cx)),
                        )
                })),
        )
        .into_any_element()
}

/// Şematik notun tamamı: başlık ve sırasıyla bloklar.
pub fn render_notes(notes: &Notes, topic: &str, lang: Lang, cx: &App) -> AnyElement {
    let title = if notes.title.is_empty() {
        topic.to_string()
    } else {
        notes.title.clone()
    };
    v_flex()
        .w_full()
        .gap_4()
        .py_2()
        .child(
            v_flex()
                .gap_0p5()
                .child(
                    div()
                        .text_xl()
                        .font_bold()
                        .text_color(cx.theme().foreground)
                        .child(title),
                )
                .child(
                    div()
                        .text_xs()
                        .text_color(cx.theme().muted_foreground)
                        .child(lang.pick("Şematik ders notu", "Schematic lesson notes")),
                ),
        )
        .children(notes.blocks.iter().enumerate().filter_map(|(idx, block)| {
            let kind = block.kind()?;
            Some(match kind {
                Kind::Section => section(idx, block, cx),
                k @ (Kind::Key | Kind::Formula | Kind::Tip | Kind::Warning) => {
                    callout(idx, k, block, lang, cx)
                }
                Kind::Table => subtle_card(cx).child(table(block, cx)).into_any_element(),
                Kind::Chart => subtle_card(cx)
                    .child(chart(idx, block, cx))
                    .into_any_element(),
                Kind::Flow => flow(block, cx),
                _ => subtle_card(cx).child(tree(block, cx)).into_any_element(),
            })
        }))
        .into_any_element()
}
