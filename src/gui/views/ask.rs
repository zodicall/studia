use super::{page_header, subtle_card, surface_card};
use crate::gui::workspace::StudiaWorkspace;
use crate::i18n::Lang;
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, Sizable as _, StyledExt as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::Input,
    scroll::ScrollableElement as _,
    shimmer::ShimmerText,
    v_flex,
};
use gpui_kit::{
    Context, InteractiveElement as _, IntoElement, ParentElement as _, Styled as _, Window, div,
    prelude::FluentBuilder as _, px,
};

pub fn render(
    ws: &mut StudiaWorkspace,
    _window: &mut Window,
    cx: &mut Context<StudiaWorkspace>,
) -> impl IntoElement {
    let lang = ws.app.lang;
    let subject = ws
        .app
        .subjects
        .get(ws.app.selected)
        .map(|s| s.name.clone())
        .unwrap_or_default();
    let answer = ws.app.answer.clone();
    let can_quiz = ws.app.can_quiz_from_answer();
    let is_busy = ws.app.is_busy();
    let ask_input = ws.ask_input.clone();

    let answer_view = (!answer.is_empty()).then(|| ws.ask_md.render_text(&answer, cx));

    let mut starters: Vec<(String, String)> = Vec::new();
    for (topic, _, _) in ws.app.weakest.iter().take(2) {
        starters.push((
            match lang {
                Lang::Tr => format!("Özetle: {topic}"),
                Lang::En => format!("Explain simply: {topic}"),
            },
            match lang {
                Lang::Tr => format!("{topic} konusunu temel örneklerle özetle."),
                Lang::En => format!("Explain {topic} with clear examples from my notes."),
            },
        ));
    }
    if starters.is_empty() {
        starters.push((
            lang.pick("Temel kavramları özetle", "Summarize key concepts")
                .into(),
            lang.pick(
                "Bu dersteki en kritik kavramları madde madde özetle.",
                "Summarize the highest-yield concepts from this course.",
            )
            .into(),
        ));
        starters.push((
            lang.pick("Hızlı 5 soruluk quiz", "Quick 5-question quiz")
                .into(),
            "/quiz 5".into(),
        ));
    }
    starters.push((
        lang.pick("Ders planını göster (/plan)", "Show study plan (/plan)")
            .into(),
        "/plan".into(),
    ));

    v_flex()
        .size_full()
        .p_6()
        .gap_4()
        .max_w(px(980.))
        .mx_auto()
        // Header Bar
        .child(
            h_flex()
                .items_center()
                .justify_between()
                .gap_3()
                .flex_wrap()
                .child(page_header(
                    LucideIcon::Brain,
                    lang.pick("AI Çalışma Eğitmeni", "AI Study Tutor"),
                    (!subject.is_empty()).then(|| subject.into()),
                    cx,
                ))
                .when(can_quiz, |row| {
                    row.child(
                        Button::new("ask-to-quiz-btn")
                            .primary()
                            .small()
                            .flex_shrink_0()
                            .icon(LucideIcon::Zap)
                            .label(lang.pick(
                                "Bu Yanıttan 5 Soruluk Quiz Üret",
                                "5-Question Quiz from Answer",
                            ))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.run_app_action(|app| app.quiz_from_answer(), cx);
                            })),
                    )
                }),
        )
        // Conversation & Answer Canvas
        .child(
            surface_card(cx)
                .flex_1()
                .min_h_0()
                .child(
                    div()
                        .id("ask-response-scroll")
                        .flex_1()
                        .min_h_0()
                        .overflow_y_scrollbar()
                        .pr_2()
                        .child(
                            v_flex()
                                .gap_3()
                                .when(answer.is_empty() && !is_busy, |col| {
                                    col.py_8()
                                        .px_4()
                                        .items_center()
                                        .gap_4()
                                        .child(
                                            div()
                                                .size(px(44.))
                                                .flex()
                                                .items_center()
                                                .justify_center()
                                                .rounded(cx.theme().radius_lg)
                                                .bg(cx.theme().primary.opacity(0.12))
                                                .border_1()
                                                .border_color(cx.theme().primary.opacity(0.25))
                                                .child(
                                                    Icon::new(LucideIcon::Sparkles)
                                                        .large()
                                                        .text_color(cx.theme().primary),
                                                ),
                                        )
                                        .child(
                                            v_flex()
                                                .items_center()
                                                .gap_1()
                                                .child(
                                                    div()
                                                        .text_base()
                                                        .font_semibold()
                                                        .text_center()
                                                        .text_color(cx.theme().foreground)
                                                        .child(lang.pick(
                                                            "Notlarına dayalı istediğin her şeyi sor veya `/` komutu çalıştır",
                                                            "Ask anything grounded in your notes, or run any `/` command",
                                                        )),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_center()
                                                        .text_color(cx.theme().muted_foreground)
                                                        .child(lang.pick(
                                                            "Hızlı başlamak için aşağıdaki önerilerden birini seçebilirsin.",
                                                            "Pick a quick starter below or type a question in the bar.",
                                                        )),
                                                ),
                                        )
                                        .child(
                                            h_flex()
                                                .gap_2()
                                                .flex_wrap()
                                                .justify_center()
                                                .children(starters.into_iter().enumerate().map(
                                                    |(idx, (label, prompt))| {
                                                        Button::new(("ask-starter", idx))
                                                            .small()
                                                            .outline()
                                                            .label(label)
                                                            .on_click(cx.listener(
                                                                move |this, _, _, cx| {
                                                                    let p = prompt.clone();
                                                                    this.run_app_action(
                                                                        move |app| {
                                                                            app.run_slash_or_ask(&p)
                                                                        },
                                                                        cx,
                                                                    );
                                                                },
                                                            ))
                                                    },
                                                )),
                                        )
                                })
                                .when_some(ws.last_asked_prompt.clone(), |col, asked| {
                                    col.when(!answer.is_empty(), |col| {
                                        col.child(
                                            div()
                                                .self_end()
                                                .max_w(px(640.))
                                                .bg(cx.theme().primary.opacity(0.12))
                                                .border_1()
                                                .border_color(cx.theme().primary.opacity(0.32))
                                                .rounded(cx.theme().radius_lg)
                                                .px_3p5()
                                                .py_2()
                                                .text_sm()
                                                .text_color(cx.theme().foreground)
                                                .child(asked),
                                        )
                                    })
                                })
                                .when_some(answer_view, |col, view| col.child(view))
                                .when(is_busy, |col| {
                                    col.child(
                                        subtle_card(cx).child(
                                            h_flex()
                                                .items_center()
                                                .gap_2()
                                                .child(
                                                    Icon::new(LucideIcon::Sparkles)
                                                        .small()
                                                        .text_color(cx.theme().primary),
                                                )
                                                .child(ShimmerText::new(lang.pick(
                                                    "Notların taranıyor ve yanıt hazırlanıyor…",
                                                    "Searching your notes and composing answer…",
                                                ))),
                                        ),
                                    )
                                }),
                        ),
                ),
        )
        // Composer Bar
        .child(
            h_flex()
                .gap_2()
                .items_center()
                .p_2()
                .rounded(cx.theme().radius_lg)
                .bg(cx.theme().popover)
                .border_1()
                .border_color(cx.theme().border)
                .when(!cx.theme().is_dark(), |d| d.shadow_xs())
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .child(Input::new(&ask_input).id("ask-prompt-input")),
                )
                .child(
                    Button::new("ask-send-btn")
                        .primary()
                        .flex_shrink_0()
                        .icon(LucideIcon::SendHorizontal)
                        .label(lang.pick("Gönder", "Send"))
                        .disabled(is_busy)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.submit_ask_input(window, cx);
                        })),
                ),
        )
}
