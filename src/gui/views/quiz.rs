use super::{icon_badge, kbd_chip, kpi_card, page_header, soft_pill, surface_card};
use crate::gui::markdown::render_markdown_view;
use crate::gui::workspace::StudiaWorkspace;
use crate::i18n::{Lang, looks_foreign_for_native};
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, Sizable as _, StyledExt as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::Input,
    progress::Progress,
    scroll::ScrollableElement as _,
    v_flex,
};
use gpui_kit::{
    Context, InteractiveElement as _, IntoElement, ParentElement as _,
    StatefulInteractiveElement as _, Styled as _, TestSupportExt as _, Window, div,
    prelude::FluentBuilder as _, px,
};

pub fn render_quiz_lobby(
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
    let saved_count = ws
        .app
        .subjects
        .get(ws.app.selected)
        .map_or(0, |s| s.questions);
    let wrong_count = ws.app.wrong_count();
    let topic_input = ws.quiz_topic_input.clone();
    let count_input = ws.quiz_count_input.clone();
    let current_count = count_input.read(cx).value().trim().to_string();
    let summary = ws.app.summary.clone();
    let summary_md = (!summary.is_empty()).then(|| ws.quiz_summary_md.render_text(&summary, cx));
    let busy = ws.app.is_busy();

    div()
        .id("quiz-lobby-scroll")
        .size_full()
        .overflow_y_scrollbar()
        .p_6()
        .child(
            v_flex()
                .max_w(px(980.))
                .mx_auto()
                .gap_5()
                .child(
                    h_flex()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .child(page_header(
                            LucideIcon::Zap,
                            lang.pick("Quiz Arenası", "Quiz Arena"),
                            (!subject.is_empty()).then(|| subject.into()),
                            cx,
                        )),
                )
                // Primary AI Quiz Generator Card
                .child(
                    surface_card(cx)
                        .p_5()
                        .child(
                            div()
                                .text_base()
                                .font_semibold()
                                .text_color(cx.theme().foreground)
                                .child(lang.pick(
                                    "Notlarından Yeni AI Quizi Oluştur",
                                    "Generate Fresh AI Quiz from Your Notes",
                                )),
                        )
                        .child(
                            h_flex()
                                .gap_3()
                                .items_center()
                                .flex_wrap()
                                .child(
                                    div()
                                        .flex_1()
                                        .min_w(px(220.))
                                        .child(Input::new(&topic_input).id("quiz-topic-input")),
                                )
                                .child(
                                    div()
                                        .w(px(90.))
                                        .child(Input::new(&count_input).id("quiz-count-input")),
                                )
                                .child(
                                    Button::new("quiz-generate-btn")
                                        .primary()
                                        .flex_shrink_0()
                                        .icon(LucideIcon::Sparkles)
                                        .label(lang.pick("Quizi Başlat", "Generate Quiz"))
                                        .disabled(busy)
                                        .on_click(cx.listener(|this, _, window, cx| {
                                            this.submit_new_quiz(window, cx);
                                        })),
                                ),
                        )
                        .child(
                            h_flex()
                                .gap_2()
                                .items_center()
                                .flex_wrap()
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(lang.pick("Hızlı adet:", "Quick count:")),
                                )
                                .children([5usize, 10, 15, 20].into_iter().map(|n| {
                                    let active = current_count == n.to_string();
                                    Button::new(("quiz-preset-count", n))
                                        .xsmall()
                                        .map(|b| if active { b.primary() } else { b.outline() })
                                        .label(format!("{n}"))
                                        .on_click(cx.listener(move |this, _, window, cx| {
                                            this.quiz_count_input.update(cx, |s, cx| {
                                                s.set_value(n.to_string(), window, cx);
                                            });
                                        }))
                                })),
                        ),
                )
                // Bento Action Row
                .child(
                    h_flex()
                        .gap_4()
                        .flex_wrap()
                        .items_stretch()
                        .child(
                            surface_card(cx)
                                .flex_1()
                                .min_w(px(210.))
                                .justify_between()
                                .child(
                                    v_flex()
                                        .gap_2()
                                        .child(
                                            h_flex()
                                                .items_center()
                                                .gap_2p5()
                                                .child(icon_badge(
                                                    LucideIcon::BookOpen,
                                                    cx.theme().primary,
                                                    cx,
                                                ))
                                                .child(
                                                    div()
                                                        .flex_1()
                                                        .min_w_0()
                                                        .text_sm()
                                                        .font_semibold()
                                                        .text_color(cx.theme().foreground)
                                                        .truncate()
                                                        .child(lang.pick(
                                                            "Kayıtlı Soru Bankası",
                                                            "Saved Question Bank",
                                                        )),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .child(match lang {
                                                    Lang::Tr => format!(
                                                        "Toplam {saved_count} kayıtlı soru havuzu."
                                                    ),
                                                    Lang::En => format!(
                                                        "{saved_count} saved question(s) in bank."
                                                    ),
                                                }),
                                        ),
                                )
                                .child(
                                    Button::new("quiz-saved-btn")
                                        .outline()
                                        .icon(LucideIcon::Play)
                                        .label(
                                            lang.pick("Cevaplanmamışları Çöz", "Play Unanswered"),
                                        )
                                        .disabled(busy)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.run_app_action(|app| app.start_saved_quiz(), cx);
                                        })),
                                ),
                        )
                        .child(
                            surface_card(cx)
                                .flex_1()
                                .min_w(px(210.))
                                .justify_between()
                                .child(
                                    v_flex()
                                        .gap_2()
                                        .child(
                                            h_flex()
                                                .items_center()
                                                .gap_2p5()
                                                .child(icon_badge(
                                                    LucideIcon::RotateCcw,
                                                    cx.theme().warning,
                                                    cx,
                                                ))
                                                .child(
                                                    div()
                                                        .flex_1()
                                                        .min_w_0()
                                                        .text_sm()
                                                        .font_semibold()
                                                        .text_color(cx.theme().foreground)
                                                        .truncate()
                                                        .child(lang.pick(
                                                            "Yanlışları Tekrarla",
                                                            "Retry Mistakes",
                                                        )),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .child(match lang {
                                                    Lang::Tr => format!(
                                                        "Son quizden {wrong_count} yanlış soru bekliyor."
                                                    ),
                                                    Lang::En => format!(
                                                        "{wrong_count} mistake(s) from your last quiz."
                                                    ),
                                                }),
                                        ),
                                )
                                .child(
                                    Button::new("quiz-retry-wrong-btn")
                                        .outline()
                                        .icon(LucideIcon::RotateCcw)
                                        .label(lang.pick("Yanlışları Çöz", "Retry Wrong"))
                                        .disabled(busy || wrong_count == 0)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.run_app_action(|app| app.retry_wrong(), cx);
                                        })),
                                ),
                        )
                        .child(
                            surface_card(cx)
                                .flex_1()
                                .min_w(px(210.))
                                .justify_between()
                                .child(
                                    v_flex()
                                        .gap_2()
                                        .child(
                                            h_flex()
                                                .items_center()
                                                .gap_2p5()
                                                .child(icon_badge(
                                                    LucideIcon::Check,
                                                    cx.theme().success,
                                                    cx,
                                                ))
                                                .child(
                                                    div()
                                                        .flex_1()
                                                        .min_w_0()
                                                        .text_sm()
                                                        .font_semibold()
                                                        .text_color(cx.theme().foreground)
                                                        .truncate()
                                                        .child(lang.pick(
                                                            "Çevrimdışı Örnek",
                                                            "Offline Sample",
                                                        )),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .child(lang.pick(
                                                    "AI bağlantısı olmadan anında deneme sorusu çöz.",
                                                    "Try an instant offline sample question.",
                                                )),
                                        ),
                                )
                                .child(
                                    Button::new("quiz-sample-btn")
                                        .outline()
                                        .icon(LucideIcon::Check)
                                        .label(lang.pick("Örnek Test (/test)", "Sample Quiz"))
                                        .disabled(busy)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.run_app_action(|app| app.start_sample_quiz(), cx);
                                        })),
                                ),
                        ),
                )
                .when_some(summary_md, |col, md| {
                    col.child(
                        surface_card(cx)
                            .child(
                                div()
                                    .text_sm()
                                    .font_semibold()
                                    .text_color(cx.theme().foreground)
                                    .child(lang.pick("Son Oturum Özeti", "Last Session Summary")),
                            )
                            .child(md),
                    )
                }),
        )
}

pub fn render_review_lobby(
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
    let (due, reviews) = ws
        .app
        .subjects
        .get(ws.app.selected)
        .map_or((0, 0), |s| (s.due, s.reviews));
    let busy = ws.app.is_busy();

    div()
        .id("review-lobby-scroll")
        .size_full()
        .overflow_y_scrollbar()
        .p_6()
        .child(
            v_flex()
                .max_w(px(900.))
                .mx_auto()
                .gap_5()
                .child(page_header(
                    LucideIcon::RotateCcw,
                    lang.pick("Tekrar Kuyruğu", "Due Review"),
                    (!subject.is_empty()).then(|| subject.clone().into()),
                    cx,
                ))
                .child(
                    h_flex()
                        .gap_4()
                        .flex_wrap()
                        .child(kpi_card(
                            lang.pick("Vadesi Gelen Tekrar", "Due Today"),
                            format!("{due}"),
                            subject.clone(),
                            LucideIcon::RotateCcw,
                            cx.theme().warning,
                            cx,
                        ))
                        .child(kpi_card(
                            lang.pick("5-Kutu Leitner Havuzu", "5-Box Leitner Pool"),
                            format!("{reviews}"),
                            lang.pick("Toplam takipli hata", "Tracked review items"),
                            LucideIcon::Layers,
                            cx.theme().primary,
                            cx,
                        )),
                )
                .child(
                    h_flex()
                        .gap_4()
                        .flex_wrap()
                        .items_stretch()
                        .child(
                            surface_card(cx)
                                .flex_1()
                                .min_w(px(260.))
                                .p_5()
                                .justify_between()
                                .child(
                                    v_flex()
                                        .gap_2()
                                        .child(
                                            h_flex()
                                                .items_center()
                                                .gap_2p5()
                                                .child(icon_badge(
                                                    LucideIcon::Sparkles,
                                                    cx.theme().primary,
                                                    cx,
                                                ))
                                                .child(
                                                    div()
                                                        .text_base()
                                                        .font_bold()
                                                        .text_color(cx.theme().foreground)
                                                        .child(lang.pick(
                                                            "AI Varyasyonlu Tekrar",
                                                            "AI Variation Review",
                                                        )),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .text_sm()
                                                .text_color(cx.theme().muted_foreground)
                                                .child(lang.pick(
                                                    "Aynı hataları ezberlemek yerine aynı kazanımı ölçen taze varyasyon sorularıyla pekiştir.",
                                                    "Practice fresh AI variations targeting the exact concepts you previously missed.",
                                                )),
                                        ),
                                )
                                .child(
                                    Button::new("review-ai-btn")
                                        .primary()
                                        .icon(LucideIcon::Sparkles)
                                        .label(lang.pick(
                                            "AI Varyasyonlarıyla Başlat",
                                            "Start AI Variation Review",
                                        ))
                                        .disabled(busy)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.run_app_action(
                                                |app| app.start_due_review(10, false),
                                                cx,
                                            );
                                        })),
                                ),
                        )
                        .child(
                            surface_card(cx)
                                .flex_1()
                                .min_w(px(260.))
                                .p_5()
                                .justify_between()
                                .child(
                                    v_flex()
                                        .gap_2()
                                        .child(
                                            h_flex()
                                                .items_center()
                                                .gap_2p5()
                                                .child(icon_badge(
                                                    LucideIcon::Play,
                                                    cx.theme().info,
                                                    cx,
                                                ))
                                                .child(
                                                    div()
                                                        .text_base()
                                                        .font_bold()
                                                        .text_color(cx.theme().foreground)
                                                        .child(lang.pick(
                                                            "Orijinal Sorularla Tekrar",
                                                            "Exact Question Review",
                                                        )),
                                                ),
                                        )
                                        .child(
                                            div()
                                                .text_sm()
                                                .text_color(cx.theme().muted_foreground)
                                                .child(lang.pick(
                                                    "AI kullanmadan doğrudan zamanı gelen orijinal soruları hızlıca çöz.",
                                                    "Solve the exact due questions offline with zero wait.",
                                                )),
                                        ),
                                )
                                .child(
                                    Button::new("review-exact-btn")
                                        .outline()
                                        .icon(LucideIcon::Play)
                                        .label(lang.pick(
                                            "Orijinalleri Çöz",
                                            "Start Exact Review",
                                        ))
                                        .disabled(busy)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.run_app_action(
                                                |app| app.start_due_review(10, true),
                                                cx,
                                            );
                                        })),
                                ),
                        ),
                ),
        )
}

pub fn render_session_stage(
    ws: &mut StudiaWorkspace,
    _window: &mut Window,
    cx: &mut Context<StudiaWorkspace>,
) -> impl IntoElement {
    let lang = ws.app.lang;
    let Some(session) = ws.app.session.as_ref() else {
        return div().into_any_element();
    };
    let total = session.questions.len();
    let answered = session.position;
    let current_num = (answered + 1).min(total);
    let correct = session.correct();
    let is_exam = session.is_exam;
    let topic = session.topic.clone();
    let subject = session.subject.clone();

    let feedback = ws.app.feedback.clone();
    let has_feedback = feedback.is_some();

    let display_idx = if has_feedback && answered > 0 {
        answered - 1
    } else {
        answered.min(total.saturating_sub(1))
    };
    let question = session.questions.get(display_idx).cloned();
    let pct = if total > 0 {
        (answered as f32 / total as f32) * 100.0
    } else {
        0.0
    };

    let mut feedback_text = feedback.unwrap_or_default();
    let mut translate_label: Option<String> = None;
    let mut translate_highlight = false;
    let mut show_translated = false;

    if let Some(ft) = ws.app.feedback_translation.as_ref() {
        show_translated = ft.show;
        translate_highlight =
            !ft.show && looks_foreign_for_native(&ft.explanation, &ws.app.native_lang);
        if ft.show {
            if let Some(tr_text) = &ft.translated {
                feedback_text = format!(
                    "{feedback_text}\n\n---\n**{}:** {tr_text}",
                    ws.app.native_lang
                );
            }
            translate_label = Some(lang.pick("Orijinal (T)", "Original (T)").into());
        } else {
            translate_label = Some(match lang {
                Lang::Tr => format!("{} Çevir (T)", ws.app.native_lang),
                Lang::En => format!("Translate to {} (T)", ws.app.native_lang),
            });
        }
    }

    let can_cuotiben = has_feedback && ws.app.last_wrong_choice.is_some();
    let is_last = answered >= total;
    let zen = ws.zen_mode;
    let busy = ws.app.is_busy();

    let stem_md = question
        .as_ref()
        .map(|q| ws.quiz_question_md.render_text(&q.value.question, cx));
    let feedback_md = has_feedback.then(|| ws.quiz_feedback_md.render_text(&feedback_text, cx));

    v_flex()
        .size_full()
        .child(
            div()
                .id("quiz-stage-scroll")
                .w_full()
                .flex_1()
                .min_h_0()
                .overflow_y_scrollbar()
                .px_6()
                .py_5()
                .child(
                    v_flex()
                        .max_w(px(860.))
                        .mx_auto()
                        .gap_4()
                        // Progress & Header
                        .child(
                            v_flex()
                                .gap_2()
                                .child(
                                    h_flex()
                                        .items_center()
                                        .justify_between()
                                        .gap_3()
                                        .flex_wrap()
                                        .child(
                                            h_flex()
                                                .flex_1()
                                                .min_w(px(180.))
                                                .items_center()
                                                .gap_2()
                                                .overflow_hidden()
                                                .child(soft_pill(
                                                    if is_exam {
                                                        lang.pick("Deneme", "Mock Exam")
                                                    } else {
                                                        lang.pick("Quiz", "Quiz")
                                                    },
                                                    if is_exam {
                                                        cx.theme().warning
                                                    } else {
                                                        cx.theme().primary
                                                    },
                                                    cx,
                                                ))
                                                .child(
                                                    div()
                                                        .flex_1()
                                                        .min_w_0()
                                                        .text_sm()
                                                        .font_semibold()
                                                        .text_color(cx.theme().foreground)
                                                        .truncate()
                                                        .child(format!("{subject} · {topic}")),
                                                ),
                                        )
                                        .child(
                                            h_flex()
                                                .flex_shrink_0()
                                                .items_center()
                                                .gap_2()
                                                .child(soft_pill(
                                                    format!("{correct}/{answered}"),
                                                    cx.theme().success,
                                                    cx,
                                                ))
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(cx.theme().muted_foreground)
                                                        .child(format!("{current_num}/{total}")),
                                                )
                                                .child(
                                                    Button::new("quiz-zen-btn")
                                                        .xsmall()
                                                        .outline()
                                                        .icon(if zen {
                                                            LucideIcon::Minimize2
                                                        } else {
                                                            LucideIcon::Maximize2
                                                        })
                                                        .label(lang.pick("Zen", "Zen"))
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.zen_mode = !this.zen_mode;
                                                            cx.notify();
                                                        })),
                                                )
                                                .child(
                                                    Button::new("quiz-end-btn")
                                                        .xsmall()
                                                        .danger()
                                                        .outline()
                                                        .icon(LucideIcon::X)
                                                        .label(
                                                            lang.pick("Bitir (Esc)", "End (Esc)"),
                                                        )
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.run_app_action(
                                                                |app| app.end_session_early(),
                                                                cx,
                                                            );
                                                        })),
                                                ),
                                        ),
                                )
                                .child(
                                    Progress::new("quiz-session-progress")
                                        .value(pct)
                                        .color(cx.theme().primary),
                                ),
                        )
                        // Question Card
                        .when_some(question, |col, q| {
                            let letters = ['A', 'B', 'C', 'D', 'E'];
                            let answer_index = q.value.answer_index;
                            let chosen_wrong = ws.app.last_wrong_choice.map(|(_, c)| c);

                            col.child(
                                surface_card(cx)
                                    .p_5()
                                    .when_some(stem_md, |card, md| card.child(md)),
                            )
                            // Choice Cards A-E
                            .child(
                                v_flex()
                                    .gap_2()
                                    .children(q.value.choices.iter().enumerate().map(
                                        |(idx, choice_text)| {
                                            let letter = letters.get(idx).copied().unwrap_or('?');
                                            let is_correct_choice =
                                                has_feedback && idx == answer_index;
                                            let is_wrong_chosen = has_feedback
                                                && chosen_wrong == Some(idx)
                                                && idx != answer_index;

                                            let border_col = if is_correct_choice {
                                                cx.theme().success
                                            } else if is_wrong_chosen {
                                                cx.theme().danger
                                            } else {
                                                cx.theme().border
                                            };
                                            let bg_col = if is_correct_choice {
                                                cx.theme().success.opacity(0.12)
                                            } else if is_wrong_chosen {
                                                cx.theme().danger.opacity(0.12)
                                            } else {
                                                cx.theme().popover
                                            };

                                            div()
                                                .id(("quiz-choice", idx))
                                                .test_support()
                                                .w_full()
                                                .px_4()
                                                .py_3()
                                                .rounded(cx.theme().radius_lg)
                                                .border_1()
                                                .border_color(border_col)
                                                .bg(bg_col)
                                                .when(!cx.theme().is_dark(), |d| d.shadow_xs())
                                                .when(!has_feedback, |d| {
                                                    d.cursor_pointer()
                                                        .hover(|s| {
                                                            s.bg(cx.theme().accent).border_color(
                                                                cx.theme().primary.opacity(0.5),
                                                            )
                                                        })
                                                        .on_click(cx.listener(
                                                            move |this, _, _, cx| {
                                                                this.run_app_action(
                                                                    move |app| {
                                                                        app.answer_current_question(
                                                                            idx,
                                                                        )
                                                                    },
                                                                    cx,
                                                                );
                                                            },
                                                        ))
                                                })
                                                .child(
                                                    h_flex()
                                                        .items_start()
                                                        .gap_3()
                                                        .child(
                                                            div()
                                                                .w(px(28.))
                                                                .h(px(28.))
                                                                .flex_shrink_0()
                                                                .flex()
                                                                .items_center()
                                                                .justify_center()
                                                                .rounded_full()
                                                                .border_1()
                                                                .border_color(border_col)
                                                                .bg(if is_correct_choice {
                                                                    cx.theme().success
                                                                } else if is_wrong_chosen {
                                                                    cx.theme().danger
                                                                } else {
                                                                    cx.theme().background
                                                                })
                                                                .text_xs()
                                                                .font_bold()
                                                                .text_color(
                                                                    if is_correct_choice
                                                                        || is_wrong_chosen
                                                                    {
                                                                        cx.theme()
                                                                            .primary_foreground
                                                                    } else {
                                                                        cx.theme().foreground
                                                                    },
                                                                )
                                                                .child(letter.to_string()),
                                                        )
                                                        .child(
                                                            div()
                                                                .flex_1()
                                                                .min_w_0()
                                                                .mt_0p5()
                                                                .text_sm()
                                                                .text_color(cx.theme().foreground)
                                                                .child(render_markdown_view(
                                                                    ("quiz-choice-md", idx),
                                                                    choice_text,
                                                                    false,
                                                                )),
                                                        )
                                                        .when(is_correct_choice, |row| {
                                                            row.child(
                                                                Icon::new(LucideIcon::CircleCheck)
                                                                    .small()
                                                                    .flex_shrink_0()
                                                                    .mt_1()
                                                                    .text_color(cx.theme().success),
                                                            )
                                                        })
                                                        .when(is_wrong_chosen, |row| {
                                                            row.child(
                                                                Icon::new(LucideIcon::CircleX)
                                                                    .small()
                                                                    .flex_shrink_0()
                                                                    .mt_1()
                                                                    .text_color(cx.theme().danger),
                                                            )
                                                        }),
                                                )
                                        },
                                    )),
                            )
                        })
                        // Feedback Card
                        .when_some(feedback_md, |col, md| {
                            col.child(
                                surface_card(cx)
                                    .border_color(if can_cuotiben {
                                        cx.theme().danger.opacity(0.6)
                                    } else {
                                        cx.theme().success.opacity(0.6)
                                    })
                                    .child(md),
                            )
                        }),
                ),
        )
        // Pinned action dock when feedback is visible so Next/Finish is always reachable
        .when(has_feedback, |root| {
            root.child(
                div()
                    .w_full()
                    .flex_shrink_0()
                    .border_t_1()
                    .border_color(cx.theme().border)
                    .bg(cx.theme().title_bar)
                    .px_6()
                    .py_2p5()
                    .child(
                        h_flex()
                            .w_full()
                            .max_w(px(860.))
                            .mx_auto()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .flex_wrap()
                            .child(
                                h_flex()
                                    .gap_2()
                                    .flex_wrap()
                                    .when_some(translate_label, |row, lbl| {
                                        row.child(
                                            Button::new("quiz-translate-feedback")
                                                .small()
                                                .map(|b| {
                                                    if show_translated || translate_highlight {
                                                        b.info()
                                                    } else {
                                                        b.outline()
                                                    }
                                                })
                                                .icon(LucideIcon::Globe)
                                                .label(lbl)
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.run_app_action(
                                                        |app| app.toggle_translate_feedback(),
                                                        cx,
                                                    );
                                                })),
                                        )
                                    })
                                    .when(can_cuotiben, |row| {
                                        row.child(
                                            Button::new("quiz-cuotiben-btn")
                                                .small()
                                                .warning()
                                                .icon(LucideIcon::Brain)
                                                .label(lang.pick(
                                                    "Cuotiben Hata Analizi (C)",
                                                    "Cuotiben Analysis (C)",
                                                ))
                                                .disabled(busy)
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.run_app_action(
                                                        |app| app.trigger_cuotiben_quiz(),
                                                        cx,
                                                    );
                                                })),
                                        )
                                    }),
                            )
                            .child(
                                Button::new("quiz-next-btn")
                                    .primary()
                                    .icon(LucideIcon::ArrowRight)
                                    .label(if is_last {
                                        lang.pick("Oturumu Tamamla", "Finish Session")
                                    } else {
                                        lang.pick("Sonraki Soru", "Next Question")
                                    })
                                    .child(kbd_chip("Enter", true, cx))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.run_app_action(|app| app.advance_quiz(), cx);
                                    })),
                            ),
                    ),
            )
        })
        .into_any_element()
}
