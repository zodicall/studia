pub mod ask;
pub mod cards;
pub mod exams;
pub mod notes;
pub mod plan;
pub mod quiz;
pub mod stats;
pub mod today;

use super::workspace::StudiaWorkspace;
use crate::app::{ANKI_TAB, DENEME_TAB, PLAN_TAB};
use crate::i18n::Lang;
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::{
    ActiveTheme as _, Icon, Sizable as _, StyledExt as _,
    button::{Button, ButtonVariants as _},
    h_flex, v_flex,
};
use gpui_kit::{
    App, Context, Div, Hsla, IntoElement, ParentElement as _, SharedString, Styled as _, Window,
    div, prelude::FluentBuilder as _, px, relative,
};

/// Elevated surface card calibrated for both Studia Light and Dark themes.
pub fn surface_card(cx: &App) -> Div {
    v_flex()
        .bg(cx.theme().popover)
        .border_1()
        .border_color(cx.theme().border)
        .rounded(cx.theme().radius_lg)
        .p_5()
        .gap_3()
        .when(!cx.theme().is_dark(), |d| d.shadow_xs())
}

/// Recessed secondary container for grouped controls, nested items, or replies.
pub fn subtle_card(cx: &App) -> Div {
    let bg = if cx.theme().is_dark() {
        cx.theme().secondary.opacity(0.55)
    } else {
        cx.theme().muted.opacity(0.65)
    };
    v_flex()
        .bg(bg)
        .border_1()
        .border_color(cx.theme().border.opacity(0.8))
        .rounded(cx.theme().radius)
        .p_3()
        .gap_2()
}

/// 32x32 tinted icon container that never shrinks inside flex rows.
pub fn icon_badge(icon: LucideIcon, tint: Hsla, cx: &App) -> Div {
    let dark = cx.theme().is_dark();
    div()
        .size(px(32.))
        .flex_shrink_0()
        .flex()
        .items_center()
        .justify_center()
        .rounded(cx.theme().radius)
        .bg(tint.opacity(if dark { 0.16 } else { 0.11 }))
        .border_1()
        .border_color(tint.opacity(if dark { 0.30 } else { 0.22 }))
        .child(Icon::new(icon).small().text_color(tint))
}

/// Soft translucent pill badge with high-contrast readable ink.
pub fn soft_pill(label: impl Into<SharedString>, tint: Hsla, cx: &App) -> Div {
    let dark = cx.theme().is_dark();
    div()
        .flex_shrink_0()
        .whitespace_nowrap()
        .px_2()
        .py_0p5()
        .rounded_full()
        .bg(tint.opacity(if dark { 0.18 } else { 0.11 }))
        .border_1()
        .border_color(tint.opacity(if dark { 0.32 } else { 0.24 }))
        .text_xs()
        .font_medium()
        .line_height(relative(1.2))
        .text_color(tint)
        .child(label.into())
}

/// Compact keyboard shortcut cap sized cleanly for buttons and command bars.
pub fn kbd_chip(label: impl Into<SharedString>, on_primary: bool, cx: &App) -> Div {
    let (bg, border, fg) = if on_primary {
        (
            cx.theme().primary_foreground.opacity(0.18),
            cx.theme().primary_foreground.opacity(0.28),
            cx.theme().primary_foreground,
        )
    } else {
        (
            cx.theme().popover,
            cx.theme().border,
            cx.theme().muted_foreground,
        )
    };
    div()
        .h(px(18.))
        .flex_shrink_0()
        .px_1p5()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(5.))
        .border_1()
        .border_color(border)
        .bg(bg)
        .text_size(px(10.5))
        .font_medium()
        .line_height(relative(1.))
        .text_color(fg)
        .child(label.into())
}

/// Consistent section header with icon badge, truncated title, and optional soft badge.
pub fn page_header(
    icon: LucideIcon,
    title: impl Into<SharedString>,
    badge: Option<SharedString>,
    cx: &App,
) -> Div {
    h_flex()
        .items_center()
        .gap_3()
        .min_w_0()
        .flex_1()
        .overflow_hidden()
        .child(icon_badge(icon, cx.theme().primary, cx))
        .child(
            div()
                .text_xl()
                .font_bold()
                .text_color(cx.theme().foreground)
                .truncate()
                .child(title.into()),
        )
        .when_some(badge, |row, b| {
            row.child(soft_pill(b, cx.theme().primary, cx))
        })
}

pub fn kpi_card(
    title: impl Into<SharedString>,
    value: impl Into<SharedString>,
    sub: impl Into<SharedString>,
    icon: LucideIcon,
    tint: Hsla,
    cx: &App,
) -> Div {
    surface_card(cx)
        .flex_1()
        .min_w(px(175.))
        .overflow_hidden()
        .p_4()
        .gap_2()
        .child(
            h_flex()
                .items_center()
                .justify_between()
                .gap_2()
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .text_xs()
                        .font_medium()
                        .text_color(cx.theme().muted_foreground)
                        .child(title.into()),
                )
                .child(icon_badge(icon, tint, cx)),
        )
        .child(
            div()
                .text_2xl()
                .font_bold()
                .text_color(cx.theme().foreground)
                .truncate()
                .child(value.into()),
        )
        .child(
            div()
                .text_xs()
                .text_color(cx.theme().muted_foreground)
                .truncate()
                .child(sub.into()),
        )
}

pub fn render_empty_workspace(
    ws: &mut StudiaWorkspace,
    _window: &mut Window,
    cx: &mut Context<StudiaWorkspace>,
) -> impl IntoElement {
    let lang = ws.app.lang;
    let title = lang.pick(
        "studia Çalışma Stüdyosuna Hoş Geldiniz",
        "Welcome to studia Study Studio",
    );
    let desc = lang.pick(
        "resources/<ders>/ klasörüne .pdf, .docx, .md veya .txt notlarınızı ekleyin; ardından kaynakları indeksleyin.",
        "Add your .pdf, .docx, .md, or .txt notes inside resources/<course>/, then index your sources.",
    );
    let steps = [
        lang.pick(
            "Örn: resources/Calculus veya resources/YDS klasörü açın",
            "Create a folder like resources/Calculus or resources/Biology",
        ),
        lang.pick(
            "Ders notlarınızı (.pdf, .docx, .md, .txt) içine bırakın",
            "Drop your study notes (.pdf, .docx, .md, .txt) inside",
        ),
        lang.pick(
            "Aşağıdaki Kaynakları İndeksle düğmesine tıklayın",
            "Click Index Sources below to build your local search index",
        ),
    ];

    div()
        .size_full()
        .flex()
        .items_center()
        .justify_center()
        .p_6()
        .child(
            surface_card(cx)
                .w_full()
                .max_w(px(560.))
                .p_6()
                .gap_5()
                .items_center()
                .child(
                    v_flex()
                        .items_center()
                        .gap_3()
                        .child(
                            div()
                                .size(px(48.))
                                .flex()
                                .items_center()
                                .justify_center()
                                .rounded(cx.theme().radius_lg)
                                .bg(cx.theme().primary.opacity(0.12))
                                .border_1()
                                .border_color(cx.theme().primary.opacity(0.25))
                                .child(
                                    Icon::new(LucideIcon::BookOpen)
                                        .large()
                                        .text_color(cx.theme().primary),
                                ),
                        )
                        .child(
                            div()
                                .text_xl()
                                .font_bold()
                                .text_center()
                                .text_color(cx.theme().foreground)
                                .child(title),
                        )
                        .child(
                            div()
                                .text_sm()
                                .text_center()
                                .text_color(cx.theme().muted_foreground)
                                .child(desc),
                        ),
                )
                .child(
                    v_flex()
                        .w_full()
                        .gap_2()
                        .children(steps.into_iter().enumerate().map(|(i, text)| {
                            subtle_card(cx).p_2p5().child(
                                h_flex()
                                    .items_center()
                                    .gap_3()
                                    .child(
                                        div()
                                            .size(px(22.))
                                            .flex_shrink_0()
                                            .flex()
                                            .items_center()
                                            .justify_center()
                                            .rounded_full()
                                            .bg(cx.theme().primary.opacity(0.14))
                                            .text_xs()
                                            .font_bold()
                                            .text_color(cx.theme().primary)
                                            .child(format!("{}", i + 1)),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .text_sm()
                                            .text_color(cx.theme().foreground)
                                            .child(text),
                                    ),
                            )
                        })),
                )
                .child(
                    h_flex()
                        .gap_2()
                        .flex_wrap()
                        .justify_center()
                        .child(
                            Button::new("empty-index-btn")
                                .primary()
                                .icon(LucideIcon::RefreshCw)
                                .label(lang.pick("Kaynakları İndeksle", "Index Sources"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.run_app_action(|app| app.begin_index(), cx);
                                })),
                        )
                        .child(
                            Button::new("empty-ai-btn")
                                .outline()
                                .icon(LucideIcon::SlidersHorizontal)
                                .label(lang.pick("AI Ayarları", "AI Settings"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.open_ai_settings_dialog(window, cx);
                                })),
                        ),
                ),
        )
}

pub fn render_active_view(
    ws: &mut StudiaWorkspace,
    window: &mut Window,
    cx: &mut Context<StudiaWorkspace>,
) -> impl IntoElement {
    if ws.app.subjects.is_empty() {
        return render_empty_workspace(ws, window, cx).into_any_element();
    }

    // Active quiz/exam/review session always opens on its focused stage when on `session_tab`.
    if ws.app.session.is_some() && ws.app.tab == ws.app.session_tab && ws.app.lesson.is_none() {
        return quiz::render_session_stage(ws, window, cx).into_any_element();
    }

    match ws.app.tab {
        0 => ask::render(ws, window, cx).into_any_element(),
        1 => quiz::render_quiz_lobby(ws, window, cx).into_any_element(),
        2 => quiz::render_review_lobby(ws, window, cx).into_any_element(),
        3 => stats::render(ws, window, cx).into_any_element(),
        4 => today::render(ws, window, cx).into_any_element(),
        x if x == DENEME_TAB => exams::render(ws, window, cx).into_any_element(),
        x if x == PLAN_TAB => plan::render(ws, window, cx).into_any_element(),
        x if x == ANKI_TAB => cards::render(ws, window, cx).into_any_element(),
        _ => today::render(ws, window, cx).into_any_element(),
    }
}

pub fn tab_title(tab: usize, lang: Lang) -> &'static str {
    match tab {
        4 => lang.pick("Bugün Kokpiti", "Today Cockpit"),
        0 => lang.pick("AI Eğitmen", "AI Tutor"),
        1 => lang.pick("Quiz Arenası", "Quiz Arena"),
        2 => lang.pick("Tekrar Kuyruğu", "Due Review"),
        7 => lang.pick("FSRS Kartları", "FSRS Cards"),
        5 => lang.pick("Denemeler & Koç", "Mock Exams"),
        6 => lang.pick("Plan Stüdyosu", "Plan Studio"),
        3 => lang.pick("Analitik", "Analytics"),
        _ => lang.pick("Çalışma", "Study"),
    }
}
