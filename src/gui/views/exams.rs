use super::{page_header, soft_pill, subtle_card, surface_card};
use crate::app::CoachReply;
use crate::gui::markdown::render_markdown_view;
use crate::gui::workspace::StudiaWorkspace;
use crate::i18n::Lang;
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, Sizable as _, StyledExt as _, WindowExt as _,
    button::{Button, ButtonVariant, ButtonVariants as _},
    h_flex,
    input::Input,
    progress::ProgressCircle,
    resizable::{h_resizable, resizable_panel},
    scroll::ScrollableElement as _,
    v_flex,
};
use gpui_kit::{
    Context, InteractiveElement as _, IntoElement, ParentElement as _, Styled as _, Window, div,
    prelude::FluentBuilder as _, px,
};

fn render_coach_studio(
    ws: &mut StudiaWorkspace,
    _window: &mut Window,
    cx: &mut Context<StudiaWorkspace>,
) -> impl IntoElement {
    let lang = ws.app.lang;
    let Some(chat) = ws.app.deneme_chat.as_ref() else {
        return div().into_any_element();
    };
    let label = chat.label.clone();
    let breakdown = chat.breakdown.clone();
    let turns = chat.turns.clone();
    let wrongs_len = chat.wrongs.len();
    let focus_info = chat.focus.and_then(|idx| {
        chat.wrongs
            .get(idx)
            .map(|w| (idx, w.number, w.question.value.question.clone()))
    });
    let chat_input = ws.deneme_chat_input.clone();
    let busy = ws.app.is_busy();

    div()
        .size_full()
        .p_4()
        .child(
            h_resizable("deneme-coach-split")
                .child(
                    resizable_panel()
                        .size_range(px(280.)..px(1400.))
                        .child(
                            surface_card(cx)
                                .size_full()
                                .min_w_0()
                                .overflow_hidden()
                                .child(
                                    h_flex()
                                        .items_center()
                                        .justify_between()
                                        .gap_2()
                                        .pb_2()
                                        .border_b_1()
                                        .border_color(cx.theme().border)
                                        .child(
                                            h_flex()
                                                .flex_1()
                                                .min_w_0()
                                                .overflow_hidden()
                                                .items_center()
                                                .gap_2()
                                                .child(
                                                    Icon::new(LucideIcon::Brain)
                                                        .small()
                                                        .flex_shrink_0()
                                                        .text_color(cx.theme().primary),
                                                )
                                                .child(
                                                    div()
                                                        .flex_1()
                                                        .min_w_0()
                                                        .text_base()
                                                        .font_bold()
                                                        .text_color(cx.theme().foreground)
                                                        .truncate()
                                                        .child(label),
                                                ),
                                        )
                                        .child(
                                            h_flex()
                                                .flex_shrink_0()
                                                .items_center()
                                                .gap_1p5()
                                                .when(wrongs_len > 0, |row| {
                                                    row.child(
                                                        Button::new("wrong-prev-btn")
                                                            .xsmall()
                                                            .outline()
                                                            .icon(LucideIcon::ChevronLeft)
                                                            .disabled(busy)
                                                            .on_click(cx.listener(
                                                                |this, _, _, cx| {
                                                                    this.run_app_action(
                                                                        |app| {
                                                                            app.step_deneme_wrong(
                                                                                false,
                                                                            )
                                                                        },
                                                                        cx,
                                                                    );
                                                                },
                                                            )),
                                                    )
                                                    .child(soft_pill(
                                                        match focus_info.as_ref() {
                                                            Some((i, num, _)) => format!(
                                                                "#{num} ({}/{wrongs_len})",
                                                                i + 1
                                                            ),
                                                            None => match lang {
                                                                Lang::Tr => {
                                                                    format!("{wrongs_len} yanlış")
                                                                }
                                                                Lang::En => {
                                                                    format!("{wrongs_len} wrong")
                                                                }
                                                            },
                                                        },
                                                        cx.theme().warning,
                                                        cx,
                                                    ))
                                                    .child(
                                                        Button::new("wrong-next-btn")
                                                            .xsmall()
                                                            .outline()
                                                            .icon(LucideIcon::ChevronRight)
                                                            .disabled(busy)
                                                            .on_click(cx.listener(
                                                                |this, _, _, cx| {
                                                                    this.run_app_action(
                                                                        |app| {
                                                                            app.step_deneme_wrong(
                                                                                true,
                                                                            )
                                                                        },
                                                                        cx,
                                                                    );
                                                                },
                                                            )),
                                                    )
                                                    .when(focus_info.is_some(), |r| {
                                                        r.child(
                                                            Button::new("deneme-cuotiben-btn")
                                                                .xsmall()
                                                                .warning()
                                                                .icon(LucideIcon::Sparkles)
                                                                .label("Cuotiben")
                                                                .disabled(busy)
                                                                .on_click(cx.listener(
                                                                    |this, _, _, cx| {
                                                                        this.run_app_action(
                                                                            |app| {
                                                                                app.trigger_cuotiben_deneme()
                                                                            },
                                                                            cx,
                                                                        );
                                                                    },
                                                                )),
                                                        )
                                                    })
                                                })
                                                .child(
                                                    Button::new("deneme-chat-close")
                                                        .xsmall()
                                                        .ghost()
                                                        .icon(LucideIcon::X)
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.app.close_deneme_chat();
                                                            cx.notify();
                                                        })),
                                                ),
                                        ),
                                )
                                .when_some(focus_info, |col, (_, num, stem)| {
                                    col.child(
                                        subtle_card(cx)
                                            .border_color(cx.theme().warning.opacity(0.6))
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .font_semibold()
                                                    .text_color(cx.theme().warning)
                                                    .child(match lang {
                                                        Lang::Tr => {
                                                            format!("Odaktaki Yanlış Soru #{num}")
                                                        }
                                                        Lang::En => {
                                                            format!("Focused Mistake #{num}")
                                                        }
                                                    }),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(cx.theme().foreground)
                                                    .child(render_markdown_view(
                                                        ("deneme-focus-stem", num),
                                                        &stem,
                                                        true,
                                                    )),
                                            ),
                                    )
                                })
                                .child(
                                    div()
                                        .id("deneme-chat-turns")
                                        .flex_1()
                                        .min_h_0()
                                        .overflow_y_scrollbar()
                                        .pr_2()
                                        .child(v_flex().gap_3().children(
                                            turns.into_iter().enumerate().map(|(idx, turn)| {
                                                let reply_text = match turn.reply {
                                                    CoachReply::Waiting => {
                                                        lang.pick("Koç inceliyor…", "Coach reviewing…")
                                                            .to_string()
                                                    }
                                                    CoachReply::Answer(ans) => ans,
                                                    CoachReply::Failed(msg) => msg.to_string(),
                                                };
                                                v_flex()
                                                    .id(("deneme-turn", idx))
                                                    .gap_2()
                                                    .when(!turn.question.is_empty(), |c| {
                                                        c.child(
                                                            div()
                                                                .self_end()
                                                                .bg(cx.theme().primary.opacity(0.15))
                                                                .border_1()
                                                                .border_color(
                                                                    cx.theme().primary.opacity(0.35),
                                                                )
                                                                .rounded(cx.theme().radius)
                                                                .px_3()
                                                                .py_2()
                                                                .text_sm()
                                                                .text_color(cx.theme().foreground)
                                                                .child(turn.question),
                                                        )
                                                    })
                                                    .child(
                                                        subtle_card(cx)
                                                            .text_sm()
                                                            .text_color(cx.theme().foreground)
                                                            .child(render_markdown_view(
                                                                ("deneme-reply-md", idx),
                                                                &reply_text,
                                                                true,
                                                            )),
                                                    )
                                            }),
                                        )),
                                )
                                .child(
                                    h_flex()
                                        .gap_2()
                                        .items_center()
                                        .child(
                                            div()
                                                .flex_1()
                                                .child(Input::new(&chat_input).id("deneme-chat-input")),
                                        )
                                        .child(
                                            Button::new("deneme-chat-send")
                                                .primary()
                                                .icon(LucideIcon::SendHorizontal)
                                                .disabled(busy)
                                                .on_click(cx.listener(|this, _, window, cx| {
                                                    this.submit_deneme_chat(window, cx);
                                                })),
                                        ),
                                ),
                        ),
                )
                .child(
                    resizable_panel()
                        .size(px(320.))
                        .size_range(px(240.)..px(600.))
                        .child(
                            surface_card(cx)
                                .size_full()
                                .min_w_0()
                                .overflow_hidden()
                                .child(
                                    div()
                                        .text_sm()
                                        .font_semibold()
                                        .pb_2()
                                        .border_b_1()
                                        .border_color(cx.theme().border)
                                        .text_color(cx.theme().foreground)
                                        .child(lang.pick(
                                            "Sınav İstatistik Dökümü",
                                            "Exam Score Breakdown",
                                        )),
                                )
                                .child(
                                    div()
                                        .id("deneme-breakdown-scroll")
                                        .flex_1()
                                        .min_h_0()
                                        .overflow_y_scrollbar()
                                        .text_xs()
                                        .text_color(cx.theme().muted_foreground)
                                        .child(breakdown),
                                ),
                        ),
                ),
        )
        .into_any_element()
}

pub fn render(
    ws: &mut StudiaWorkspace,
    _window: &mut Window,
    cx: &mut Context<StudiaWorkspace>,
) -> impl IntoElement {
    if ws.app.deneme_chat.is_some() {
        return render_coach_studio(ws, _window, cx).into_any_element();
    }

    let lang = ws.app.lang;
    let subject = ws
        .app
        .subjects
        .get(ws.app.selected)
        .map(|s| s.name.clone())
        .unwrap_or_default();
    let exam_q_count = ws.app.course.exam_question_count();
    let busy = ws.app.is_busy();
    let items: Vec<(i64, usize, i64, i64, String, String)> = ws
        .app
        .deneme_items
        .iter()
        .enumerate()
        .map(|(idx, item)| {
            (
                item.id,
                idx,
                item.correct,
                item.total,
                item.ended.format("%Y-%m-%d %H:%M").to_string(),
                item.topic.clone(),
            )
        })
        .collect();

    div()
        .id("exams-list-scroll")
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
                        .flex_wrap()
                        .child(page_header(
                            LucideIcon::Trophy,
                            lang.pick("Deneme Sınavları & Koç", "Mock Exams & Coach"),
                            (!subject.is_empty()).then(|| subject.into()),
                            cx,
                        ))
                        .child(
                            Button::new("exam-start-btn")
                                .primary()
                                .flex_shrink_0()
                                .icon(LucideIcon::Play)
                                .label(match lang {
                                    Lang::Tr => format!("Yeni Deneme Başlat ({exam_q_count} soru)"),
                                    Lang::En => format!("Start Mock Exam ({exam_q_count} Qs)"),
                                })
                                .disabled(busy)
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.run_app_action(|app| app.start_mock_exam(None), cx);
                                })),
                        ),
                )
                .when(items.is_empty(), |col| {
                    col.child(
                        surface_card(cx).p_6().items_center().child(
                            div()
                                .text_sm()
                                .text_color(cx.theme().muted_foreground)
                                .child(lang.pick(
                                    "Bu ders için tamamlanmış deneme sınavı henüz yok. Yukarıdan yeni bir deneme başlatabilirsin.",
                                    "No completed mock exams for this course yet. Launch one above to track full exam readiness.",
                                )),
                        ),
                    )
                })
                .children(items.into_iter().map(|(id, idx, correct, total, date, topic)| {
                    let pct = if total > 0 {
                        (correct as f32 / total as f32) * 100.0
                    } else {
                        0.0
                    };
                    let ring_color = if pct >= 75.0 {
                        cx.theme().success
                    } else if pct >= 50.0 {
                        cx.theme().warning
                    } else {
                        cx.theme().danger
                    };
                    let entity = cx.entity().downgrade();
                    surface_card(cx)
                        .id(("exam-row", idx))
                        .child(
                            h_flex()
                                .items_center()
                                .justify_between()
                                .gap_4()
                                .flex_wrap()
                                .child(
                                    h_flex()
                                        .flex_1()
                                        .min_w(px(220.))
                                        .overflow_hidden()
                                        .items_center()
                                        .gap_4()
                                        .child(
                                            ProgressCircle::new(("exam-ring", idx))
                                                .size(px(46.))
                                                .value(pct)
                                                .color(ring_color)
                                                .child(
                                                    div()
                                                        .text_size(px(11.))
                                                        .font_bold()
                                                        .text_color(cx.theme().foreground)
                                                        .child(format!("{pct:.0}%")),
                                                ),
                                        )
                                        .child(
                                            v_flex()
                                                .flex_1()
                                                .min_w_0()
                                                .gap_0p5()
                                                .child(
                                                    div()
                                                        .text_base()
                                                        .font_bold()
                                                        .text_color(cx.theme().foreground)
                                                        .truncate()
                                                        .child(match lang {
                                                            Lang::Tr => format!(
                                                                "Deneme {} · {correct}/{total} ({pct:.0}%)",
                                                                idx + 1
                                                            ),
                                                            Lang::En => format!(
                                                                "Exam {} · {correct}/{total} ({pct:.0}%)",
                                                                idx + 1
                                                            ),
                                                        }),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(cx.theme().muted_foreground)
                                                        .truncate()
                                                        .child(format!("{topic} · {date}")),
                                                ),
                                        ),
                                )
                                .child(
                                    h_flex()
                                        .flex_shrink_0()
                                        .gap_2()
                                        .child(
                                            Button::new(("exam-coach-btn", idx))
                                                .primary()
                                                .small()
                                                .icon(LucideIcon::Brain)
                                                .label(lang.pick(
                                                    "Koçla Değerlendir",
                                                    "Discuss with Coach",
                                                ))
                                                .disabled(busy)
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.run_app_action(
                                                        move |app| {
                                                            app.select_and_open_deneme_chat(idx)
                                                        },
                                                        cx,
                                                    );
                                                })),
                                        )
                                        .child(
                                            Button::new(("exam-delete-btn", idx))
                                                .small()
                                                .danger()
                                                .outline()
                                                .icon(LucideIcon::Trash)
                                                .on_click(move |_, window, cx| {
                                                    let entity = entity.clone();
                                                    window.open_alert_dialog(cx, move |alert, _, _| {
                                                        let entity = entity.clone();
                                                        alert
                                                            .title(lang.pick(
                                                                "Deneme Silinsin mi?",
                                                                "Delete Mock Exam?",
                                                            ))
                                                            .description(lang.pick(
                                                                "Bu işlem geri alınamaz ve deneme istatistiklerden çıkarılır.",
                                                                "This action cannot be undone and removes this exam from statistics.",
                                                            ))
                                                            .show_cancel(true)
                                                            .ok_variant(ButtonVariant::Danger)
                                                            .ok_text(lang.pick("Sil", "Delete"))
                                                            .cancel_text(lang.pick("Vazgeç", "Cancel"))
                                                            .on_ok(move |_, _, cx| {
                                                                let _ = entity.update(cx, |ws, cx| {
                                                                    ws.run_app_action(
                                                                        move |app| {
                                                                            app.delete_deneme_by_id(id)
                                                                        },
                                                                        cx,
                                                                    );
                                                                });
                                                                true
                                                            })
                                                    });
                                                }),
                                        ),
                                ),
                        )
                })),
        )
        .into_any_element()
}
