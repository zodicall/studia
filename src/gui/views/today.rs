use super::{icon_badge, soft_pill, subtle_card, surface_card};
use crate::app::{CoachMode, CoachReply};
use crate::gui::markdown::render_markdown_view;
use crate::gui::workspace::StudiaWorkspace;
use crate::i18n::{Lang, looks_foreign_for_native};
use crate::plan;
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, Sizable as _, StyledExt as _,
    alert::{Alert, AlertVariant},
    button::{Button, ButtonVariants as _},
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

fn render_lesson_studio(
    ws: &mut StudiaWorkspace,
    _window: &mut Window,
    cx: &mut Context<StudiaWorkspace>,
) -> impl IntoElement {
    let lang = ws.app.lang;
    let topic = ws.app.lesson_topic.clone();
    let show_translated = ws.app.lesson_show_translated;
    let body = if show_translated {
        ws.app
            .lesson_translated
            .clone()
            .or_else(|| ws.app.lesson.clone())
            .unwrap_or_default()
    } else {
        ws.app.lesson.clone().unwrap_or_default()
    };
    let foreign_hint = !show_translated && looks_foreign_for_native(&body, &ws.app.native_lang);
    let turns = ws.app.lesson_turns.clone();
    let native_lang = ws.app.native_lang.clone();

    let has_notes = ws.app.lesson_notes.is_some();
    let show_notes = has_notes && ws.app.lesson_show_notes;
    let lesson_view = if show_notes && let Some(notes) = &ws.app.lesson_notes {
        super::notes::render_notes(notes, &topic, lang, cx)
    } else {
        ws.lesson_md.render_text(&body, cx).into_any_element()
    };
    let lesson_input = ws.lesson_chat_input.clone();

    div()
        .size_full()
        .p_4()
        .child(
            h_resizable("lesson-studio-split")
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
                                                .items_center()
                                                .gap_2()
                                                .min_w_0()
                                                .overflow_hidden()
                                                .child(
                                                    Icon::new(LucideIcon::BookOpen)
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
                                                        .child(topic),
                                                )
                                                .when(show_translated, |row| {
                                                    row.child(soft_pill(
                                                        native_lang.clone(),
                                                        cx.theme().info,
                                                        cx,
                                                    ))
                                                }),
                                        )
                                        .child(
                                            h_flex()
                                                .flex_shrink_0()
                                                .items_center()
                                                .gap_1p5()
                                                .child(
                                                        Button::new("lesson-notes-btn")
                                                            .small()
                                                            .map(|b| if show_notes { b.info() } else { b.outline() })
                                                            .when(!has_notes, |b| {
                                                                b.tooltip(lang.pick(
                                                                    "Şematik notu AI ile oluştur",
                                                                    "Generate schematic notes with AI",
                                                                ))
                                                            })
                                                            .icon(if show_notes {
                                                                LucideIcon::BookOpen
                                                            } else {
                                                                LucideIcon::NotebookPen
                                                            })
                                                            .label(if show_notes {
                                                                lang.pick("Anlatım", "Lesson")
                                                            } else {
                                                                lang.pick("Şematik", "Schematic")
                                                            })
                                                            .on_click(cx.listener(|this, _, _, cx| {
                                                                this.run_app_action(
                                                                    |app| app.toggle_lesson_notes(),
                                                                    cx,
                                                                );
                                                            })),
                                                )
                                                .when(has_notes, |row| {
                                                    row.child(
                                                        Button::new("lesson-notes-export-btn")
                                                            .small()
                                                            .ghost()
                                                            .icon(LucideIcon::FileDown)
                                                            .tooltip(lang.pick(
                                                                "Şematik notu PDF ve Markdown olarak dışa aktar",
                                                                "Export schematic notes as PDF and Markdown",
                                                            ))
                                                            .on_click(cx.listener(|this, _, _, cx| {
                                                                this.run_app_action(
                                                                    |app| app.export_lesson_notes(),
                                                                    cx,
                                                                );
                                                            })),
                                                    )
                                                })
                                                .child(
                                                    Button::new("lesson-translate-btn")
                                                        .small()
                                                        .map(|b| {
                                                            if show_translated || foreign_hint {
                                                                b.info()
                                                            } else {
                                                                b.outline()
                                                            }
                                                        })
                                                        .icon(LucideIcon::Globe)
                                                        .label(if show_translated {
                                                            lang.pick("Orijinal", "Original")
                                                                .to_string()
                                                        } else {
                                                            match lang {
                                                                Lang::Tr => {
                                                                    format!("{native_lang} Çevir")
                                                                }
                                                                Lang::En => {
                                                                    format!(
                                                                        "Translate ({native_lang})"
                                                                    )
                                                                }
                                                            }
                                                        })
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.run_app_action(
                                                                |app| app.toggle_translate_lesson(),
                                                                cx,
                                                            );
                                                        })),
                                                )
                                                .child(
                                                    Button::new("lesson-start-quiz-btn")
                                                        .small()
                                                        .primary()
                                                        .icon(LucideIcon::Play)
                                                        .label(lang.pick(
                                                            "5 Soruluk Teste Geç",
                                                            "Start Quick Check",
                                                        ))
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.run_app_action(
                                                                |app| app.send_lesson_followup(""),
                                                                cx,
                                                            );
                                                        })),
                                                )
                                                .child(
                                                    Button::new("lesson-close-btn")
                                                        .small()
                                                        .ghost()
                                                        .icon(LucideIcon::X)
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.run_app_action(
                                                                |app| app.close_lesson(),
                                                                cx,
                                                            );
                                                        })),
                                                ),
                                        ),
                                )
                                .child(
                                    div()
                                        .id("lesson-body-scroll")
                                        .flex_1()
                                        .min_h_0()
                                        .overflow_y_scrollbar()
                                        .pr_2()
                                        .child(lesson_view),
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
                                    h_flex()
                                        .items_center()
                                        .gap_2()
                                        .pb_2()
                                        .border_b_1()
                                        .border_color(cx.theme().border)
                                        .child(
                                            Icon::new(LucideIcon::Brain)
                                                .small()
                                                .text_color(cx.theme().primary),
                                        )
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .text_sm()
                                                .font_semibold()
                                                .text_color(cx.theme().foreground)
                                                .truncate()
                                                .child(lang.pick(
                                                    "Ders İçi AI Soru-Cevap",
                                                    "Lesson Q&A Assistant",
                                                )),
                                        ),
                                )
                                .child(
                                    div()
                                        .id("lesson-chat-scroll")
                                        .flex_1()
                                        .min_h_0()
                                        .overflow_y_scrollbar()
                                        .pr_2()
                                        .child(
                                            v_flex()
                                                .gap_3()
                                                .when(turns.is_empty(), |col| {
                                                    col.child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(cx.theme().muted_foreground)
                                                            .child(lang.pick(
                                                                "Anlatımla ilgili kafana takılan bir noktayı sorabilir veya hazır olduğunda Quick Check'e geçebilirsin.",
                                                                "Ask a follow-up question about this lesson or jump into the Quick Check when ready.",
                                                            )),
                                                    )
                                                })
                                                .children(turns.into_iter().enumerate().map(
                                                    |(idx, turn)| {
                                                        let reply_text = match turn.reply {
                                                            CoachReply::Waiting => lang
                                                                .pick("Düşünüyor…", "Thinking…")
                                                                .to_string(),
                                                            CoachReply::Answer(ans) => ans,
                                                            CoachReply::Failed(msg) => {
                                                                msg.to_string()
                                                            }
                                                        };
                                                        v_flex()
                                                            .id(("lesson-turn", idx))
                                                            .gap_2()
                                                            .when(!turn.question.is_empty(), |c| {
                                                                c.child(
                                                                    div()
                                                                        .self_end()
                                                                        .bg(cx
                                                                            .theme()
                                                                            .primary
                                                                            .opacity(0.15))
                                                                        .border_1()
                                                                        .border_color(
                                                                            cx.theme()
                                                                                .primary
                                                                                .opacity(0.35),
                                                                        )
                                                                        .rounded(cx.theme().radius)
                                                                        .px_3()
                                                                        .py_2()
                                                                        .text_sm()
                                                                        .text_color(
                                                                            cx.theme().foreground,
                                                                        )
                                                                        .child(turn.question),
                                                                )
                                                            })
                                                            .child(
                                                                subtle_card(cx)
                                                                    .text_sm()
                                                                    .text_color(
                                                                        cx.theme().foreground,
                                                                    )
                                                                    .child(render_markdown_view(
                                                                        ("lesson-reply-md", idx),
                                                                        &reply_text,
                                                                        true,
                                                                    )),
                                                            )
                                                    },
                                                )),
                                        ),
                                )
                                .child(
                                    h_flex()
                                        .gap_2()
                                        .items_center()
                                        .child(
                                            div()
                                                .flex_1()
                                                .child(Input::new(&lesson_input).id("lesson-chat-input")),
                                        )
                                        .child(
                                            Button::new("lesson-chat-send")
                                                .primary()
                                                .icon(LucideIcon::SendHorizontal)
                                                .disabled(ws.app.is_busy())
                                                .on_click(cx.listener(|this, _, window, cx| {
                                                    this.submit_lesson_chat(window, cx);
                                                })),
                                        ),
                                ),
                        ),
                ),
        )
}

pub fn render(
    ws: &mut StudiaWorkspace,
    window: &mut Window,
    cx: &mut Context<StudiaWorkspace>,
) -> impl IntoElement {
    if ws.app.lesson.is_some() {
        return render_lesson_studio(ws, window, cx).into_any_element();
    }

    let lang = ws.app.lang;
    let subject = ws
        .app
        .subjects
        .get(ws.app.selected)
        .map(|s| s.name.clone())
        .unwrap_or_default();
    let due_questions = ws.app.subjects.get(ws.app.selected).map_or(0, |s| s.due);
    let due_cards = ws.app.anki_stats.due_learning + ws.app.anki_stats.due_reviews;

    let current_day = ws.app.plan_day();
    let total_days = ws.app.course.plan.len();
    let day_info = plan::day(&ws.app.course.plan, current_day);
    let start_date = plan::start_date(&ws.app.store, &subject).ok().flatten();
    let done_flags = start_date
        .and_then(|start| {
            plan::day_done(
                &ws.app.store,
                &subject,
                &ws.app.course.plan,
                start,
                current_day,
            )
            .ok()
        })
        .unwrap_or_default();
    let mut done_count = 0usize;
    let task_rows: Vec<(usize, String, String, bool)> = day_info
        .as_ref()
        .map(|info| {
            info.tasks
                .iter()
                .enumerate()
                .map(|(idx, task)| {
                    let done = done_flags.get(idx).copied().unwrap_or(false);
                    if done {
                        done_count += 1;
                    }
                    (idx, task.command.clone(), task.label.clone(), done)
                })
                .collect()
        })
        .unwrap_or_default();

    let day_progress_pct = if task_rows.is_empty() {
        let (c, t) = ws
            .app
            .accuracy
            .iter()
            .find(|(name, _, _)| name == &subject)
            .map_or((0, 0), |(_, c, t)| (*c, *t));
        if t > 0 {
            (c as f32 / t as f32) * 100.0
        } else {
            0.0
        }
    } else {
        (done_count as f32 / task_rows.len() as f32) * 100.0
    };

    let plan_subtitle = match ws.app.plan {
        plan::Status::NotStarted if total_days > 0 => lang
            .pick(
                "Plan hazır, henüz başlatılmadı",
                "Study plan ready — not started yet",
            )
            .to_string(),
        plan::Status::Upcoming { start } => match lang {
            Lang::Tr => format!("Plan başlangıcı: {start}"),
            Lang::En => format!("Starts on {start}"),
        },
        plan::Status::Active { day, .. } => match lang {
            Lang::Tr => format!("Aktif Program · Gün {day}/{total_days}"),
            Lang::En => format!("Active Program · Day {day}/{total_days}"),
        },
        plan::Status::Finished { .. } => match lang {
            Lang::Tr => format!("{total_days} günlük program tamamlandı"),
            Lang::En => format!("{total_days}-day program completed"),
        },
        plan::Status::NotStarted => lang
            .pick("Henüz çalışma planı yok", "No study plan configured yet")
            .to_string(),
    };

    let proposal = ws.app.plan_proposal.clone();
    let coach_step = ws.app.coach_step.clone();
    let coach_note = ws.app.coach_note.clone();
    let coach_mode = ws.app.coach_mode;
    let weakest = ws.app.weakest.first().map(|(t, _, _)| t.clone());

    div()
        .id("today-cockpit-scroll")
        .size_full()
        .overflow_y_scrollbar()
        .p_6()
        .child(
            v_flex()
                .max_w(px(1100.))
                .mx_auto()
                .gap_5()
                // Hero Cockpit Banner
                .child(
                    surface_card(cx)
                        .p_5()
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
                                        .items_center()
                                        .gap_4()
                                        .child(
                                            ProgressCircle::new("hero-day-ring")
                                                .size(px(58.))
                                                .value(day_progress_pct)
                                                .color(cx.theme().primary)
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_bold()
                                                        .text_color(cx.theme().foreground)
                                                        .child(format!("{day_progress_pct:.0}%")),
                                                ),
                                        )
                                        .child(
                                            v_flex()
                                                .flex_1()
                                                .min_w_0()
                                                .gap_1()
                                                .child(
                                                    div()
                                                        .text_xl()
                                                        .font_bold()
                                                        .text_color(cx.theme().foreground)
                                                        .truncate()
                                                        .child(subject.clone()),
                                                )
                                                .child(
                                                    div()
                                                        .text_sm()
                                                        .text_color(cx.theme().muted_foreground)
                                                        .truncate()
                                                        .child(plan_subtitle),
                                                ),
                                        ),
                                )
                                .child(
                                    h_flex()
                                        .gap_2()
                                        .flex_wrap()
                                        .when(due_questions > 0, |row| {
                                            row.child(
                                                Button::new("hero-due-quiz")
                                                    .primary()
                                                    .icon(LucideIcon::RotateCcw)
                                                    .label(match lang {
                                                        Lang::Tr => {
                                                            format!("{due_questions} Tekrar Çöz")
                                                        }
                                                        Lang::En => {
                                                            format!("Review {due_questions} Due")
                                                        }
                                                    })
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.run_app_action(
                                                            |app| app.start_due_review(10, false),
                                                            cx,
                                                        );
                                                    })),
                                            )
                                        })
                                        .when(due_cards > 0, |row| {
                                            row.child(
                                                Button::new("hero-due-fsrs")
                                                    .info()
                                                    .icon(LucideIcon::Layers)
                                                    .label(match lang {
                                                        Lang::Tr => {
                                                            format!("{due_cards} FSRS Kart")
                                                        }
                                                        Lang::En => {
                                                            format!("{due_cards} FSRS Cards")
                                                        }
                                                    })
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.run_app_action(
                                                            |app| {
                                                                app.select_tab(crate::app::ANKI_TAB)?;
                                                                app.start_anki_review()
                                                            },
                                                            cx,
                                                        );
                                                    })),
                                            )
                                        })
                                        .when_some(weakest, |row, topic| {
                                            row.child(
                                                Button::new("hero-weakest-btn")
                                                    .outline()
                                                    .icon(LucideIcon::Target)
                                                    .label(match lang {
                                                        Lang::Tr => format!("Güçlendir: {topic}"),
                                                        Lang::En => format!("Drill: {topic}"),
                                                    })
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        let t = topic.clone();
                                                        this.run_app_action(
                                                            move |app| app.start_new_quiz(&t, 5),
                                                            cx,
                                                        );
                                                    })),
                                            )
                                        }),
                                ),
                        ),
                )
                // Adaptive Coach Plan Proposal Banner
                .when_some(proposal, |col, prop| {
                    col.child(
                        surface_card(cx)
                            .border_color(cx.theme().warning)
                            .child(
                                Alert::new("plan-adapt-alert", prop.summary)
                                    .with_variant(AlertVariant::Warning)
                                    .title(lang.pick(
                                        "Koç Plan Güncellemesi Önerdi",
                                        "Adaptive Plan Adjustment Proposed",
                                    )),
                            )
                            .child(
                                h_flex()
                                    .gap_2()
                                    .justify_end()
                                    .child(
                                        Button::new("reject-adapt-btn")
                                            .outline()
                                            .label(lang.pick("Mevcut Planı Koru", "Keep Current Plan"))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.run_app_action(
                                                    |app| app.reject_plan_proposal(),
                                                    cx,
                                                );
                                            })),
                                    )
                                    .child(
                                        Button::new("accept-adapt-btn")
                                            .primary()
                                            .icon(LucideIcon::Check)
                                            .label(lang.pick("Güncellemeyi Uygula", "Apply Update"))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.run_app_action(
                                                    |app| app.accept_plan_proposal(),
                                                    cx,
                                                );
                                            })),
                                    ),
                            ),
                    )
                })
                // AI Coach Spotlight Card
                .child(
                    surface_card(cx).child(
                        h_flex()
                            .items_center()
                            .justify_between()
                            .gap_3()
                            .child(
                                h_flex()
                                    .flex_1()
                                    .items_center()
                                    .gap_3()
                                    .min_w_0()
                                    .overflow_hidden()
                                    .child(icon_badge(LucideIcon::Sparkles, cx.theme().primary, cx))
                                    .child(
                                        v_flex()
                                            .flex_1()
                                            .gap_1()
                                            .min_w_0()
                                            .child(
                                                h_flex()
                                                    .items_center()
                                                    .gap_2()
                                                    .child(
                                                        div()
                                                            .text_sm()
                                                            .font_semibold()
                                                            .text_color(cx.theme().foreground)
                                                            .child(lang.pick(
                                                                "Adaptif AI Koç",
                                                                "Adaptive AI Coach",
                                                            )),
                                                    )
                                                    .child(soft_pill(
                                                        match coach_mode {
                                                            CoachMode::On => {
                                                                lang.pick("Açık", "Active")
                                                            }
                                                            CoachMode::Paused => {
                                                                lang.pick("Durakladı", "Paused")
                                                            }
                                                            CoachMode::Off => {
                                                                lang.pick("Kapalı", "Off")
                                                            }
                                                        },
                                                        match coach_mode {
                                                            CoachMode::On => cx.theme().success,
                                                            CoachMode::Paused => cx.theme().warning,
                                                            CoachMode::Off => {
                                                                cx.theme().muted_foreground
                                                            }
                                                        },
                                                        cx,
                                                    )),
                                            )
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(cx.theme().muted_foreground)
                                                    .truncate()
                                                    .child(
                                                        if let Some(step) = coach_step {
                                                            format!("{} — {}", step.label, step.reason)
                                                        } else if !coach_note.is_empty() {
                                                            coach_note
                                                        } else {
                                                            lang.pick(
                                                                "Koç sıradaki en verimli çalışma adımını otomatik seçer.",
                                                                "Coach automatically picks and launches your highest-impact next step.",
                                                            )
                                                            .to_string()
                                                        },
                                                    ),
                                            ),
                                    ),
                            )
                            .child(
                                Button::new("coach-card-toggle")
                                    .small()
                                    .outline()
                                    .flex_shrink_0()
                                    .label(match coach_mode {
                                        CoachMode::On => lang.pick("Durdur", "Disable"),
                                        CoachMode::Paused => lang.pick("Sürdür", "Resume"),
                                        CoachMode::Off => lang.pick("Etkinleştir", "Enable"),
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.run_app_action(|app| app.toggle_coach(), cx);
                                    })),
                            ),
                    ),
                )
                // Study Plan Section
                .child(
                    surface_card(cx)
                        .child(
                            h_flex()
                                .items_center()
                                .justify_between()
                                .gap_3()
                                .flex_wrap()
                                .child(
                                    h_flex()
                                        .flex_1()
                                        .min_w(px(200.))
                                        .items_center()
                                        .gap_2p5()
                                        .overflow_hidden()
                                        .child(icon_badge(
                                            LucideIcon::Calendar,
                                            cx.theme().primary,
                                            cx,
                                        ))
                                        .child(
                                            div()
                                                .flex_1()
                                                .min_w_0()
                                                .text_base()
                                                .font_bold()
                                                .text_color(cx.theme().foreground)
                                                .truncate()
                                                .child(match day_info.as_ref() {
                                                    Some(info) => match lang {
                                                        Lang::Tr => {
                                                            format!(
                                                                "Gün {}/{total_days} · {}",
                                                                info.day, info.title
                                                            )
                                                        }
                                                        Lang::En => {
                                                            format!(
                                                                "Day {}/{total_days} · {}",
                                                                info.day, info.title
                                                            )
                                                        }
                                                    },
                                                    None => lang
                                                        .pick("Çalışma Planı", "Study Plan")
                                                        .to_string(),
                                                }),
                                        ),
                                )
                                .child(
                                    h_flex()
                                        .flex_shrink_0()
                                        .items_center()
                                        .gap_1p5()
                                        .flex_wrap()
                                        .when(total_days > 0, |row| {
                                            row.child(
                                                Button::new("plan-prev-day")
                                                    .small()
                                                    .outline()
                                                    .icon(LucideIcon::ChevronLeft)
                                                    .disabled(current_day <= 1)
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.app.plan_prev_day();
                                                        cx.notify();
                                                    })),
                                            )
                                            .child(
                                                Button::new("plan-today-day")
                                                    .small()
                                                    .outline()
                                                    .label(lang.pick("Bugün", "Today"))
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.app.plan_today();
                                                        cx.notify();
                                                    })),
                                            )
                                            .child(
                                                Button::new("plan-next-day")
                                                    .small()
                                                    .outline()
                                                    .icon(LucideIcon::ChevronRight)
                                                    .disabled(current_day >= total_days)
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.app.plan_next_day();
                                                        cx.notify();
                                                    })),
                                            )
                                        })
                                        .when(
                                            total_days > 0
                                                && matches!(ws.app.plan, plan::Status::NotStarted),
                                            |row| {
                                                row.child(
                                                    Button::new("plan-start-today")
                                                        .small()
                                                        .primary()
                                                        .icon(LucideIcon::Play)
                                                        .label(lang.pick(
                                                            "Bugünden Başlat",
                                                            "Start Today",
                                                        ))
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.run_app_action(
                                                                |app| app.plan_start(),
                                                                cx,
                                                            );
                                                        })),
                                                )
                                            },
                                        )
                                        .child(
                                            Button::new("plan-open-studio")
                                                .small()
                                                .outline()
                                                .icon(LucideIcon::Sparkles)
                                                .label(lang.pick("AI Planla", "AI Planner"))
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.run_app_action(
                                                        |app| app.open_plan_studio_ai(),
                                                        cx,
                                                    );
                                                })),
                                        )
                                        .child(
                                            Button::new("plan-open-editor")
                                                .small()
                                                .outline()
                                                .icon(LucideIcon::Settings)
                                                .label(lang.pick("Düzenle", "Edit"))
                                                .on_click(cx.listener(|this, _, window, cx| {
                                                    this.open_plan_editor_dialog(window, cx);
                                                })),
                                        ),
                                ),
                        )
                        .when(total_days > 1, |card| {
                            let window_len = total_days.min(14);
                            let start = current_day
                                .saturating_sub(window_len / 2)
                                .max(1)
                                .min(total_days.saturating_sub(window_len).saturating_add(1).max(1));
                            let end = (start + window_len - 1).min(total_days);

                            card.child(
                                h_flex()
                                    .items_center()
                                    .gap_1p5()
                                    .flex_wrap()
                                    .children((start..=end).map(|d| {
                                        let active = d == current_day;
                                        Button::new(("plan-day-pill", d))
                                            .xsmall()
                                            .map(|b| if active { b.primary() } else { b.outline() })
                                            .label(match lang {
                                                Lang::Tr => format!("G{d}"),
                                                Lang::En => format!("D{d}"),
                                            })
                                            .on_click(cx.listener(move |this, _, _, cx| {
                                                this.app.set_plan_day(d);
                                                cx.notify();
                                            }))
                                    }))
                                    .when(total_days > 14, |row| {
                                        row.child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .ml_1()
                                                .child(format!("{start}–{end}/{total_days}")),
                                        )
                                    }),
                            )
                        })
                        .when(total_days == 0, |card| {
                            card.child(
                                subtle_card(cx)
                                    .p_4()
                                    .items_center()
                                    .child(
                                        div()
                                            .text_sm()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(lang.pick(
                                                "Bu ders için henüz plan yok. AI Plan Stüdyosu ile hedeflerine göre saniyeler içinde program oluşturabilirsin.",
                                                "No plan yet for this course. Launch AI Plan Studio to generate a tailored multi-day schedule.",
                                            )),
                                    ),
                            )
                        })
                        .when(!task_rows.is_empty(), |card| {
                            card.child(v_flex().gap_2().children(task_rows.into_iter().map(
                                |(idx, cmd, label, done)| {
                                    let badge = if cmd.is_empty() {
                                        lang.pick("Okuma", "Read")
                                    } else {
                                        cmd.split_whitespace().next().unwrap_or("")
                                    };
                                    h_flex()
                                        .id(("today-task", idx))
                                        .items_center()
                                        .justify_between()
                                        .gap_3()
                                        .px_3()
                                        .py_2p5()
                                        .rounded(cx.theme().radius)
                                        .border_1()
                                        .border_color(if done {
                                            cx.theme().success.opacity(0.4)
                                        } else {
                                            cx.theme().border
                                        })
                                        .bg(if done {
                                            cx.theme().success.opacity(0.08)
                                        } else if cx.theme().is_dark() {
                                            cx.theme().secondary.opacity(0.4)
                                        } else {
                                            cx.theme().muted.opacity(0.45)
                                        })
                                        .hover(|s| s.bg(cx.theme().accent.opacity(0.65)))
                                        .child(
                                            h_flex()
                                                .flex_1()
                                                .items_center()
                                                .gap_2p5()
                                                .min_w_0()
                                                .overflow_hidden()
                                                .child(
                                                    Icon::new(if done {
                                                        LucideIcon::CircleCheck
                                                    } else {
                                                        LucideIcon::Play
                                                    })
                                                    .small()
                                                    .flex_shrink_0()
                                                    .text_color(if done {
                                                        cx.theme().success
                                                    } else {
                                                        cx.theme().primary
                                                    }),
                                                )
                                                .child(soft_pill(
                                                    badge.to_string(),
                                                    if done {
                                                        cx.theme().success
                                                    } else {
                                                        cx.theme().muted_foreground
                                                    },
                                                    cx,
                                                ))
                                                .child(
                                                    div()
                                                        .flex_1()
                                                        .min_w_0()
                                                        .text_sm()
                                                        .text_color(if done {
                                                            cx.theme().muted_foreground
                                                        } else {
                                                            cx.theme().foreground
                                                        })
                                                        .truncate()
                                                        .child(label),
                                                ),
                                        )
                                        .child(
                                            Button::new(("run-task-btn", idx))
                                                .small()
                                                .flex_shrink_0()
                                                .map(|b| if done { b.outline() } else { b.primary() })
                                                .label(if done {
                                                    lang.pick("Tekrar Aç", "Reopen")
                                                } else {
                                                    lang.pick("Başlat", "Start")
                                                })
                                                .disabled(ws.app.is_busy())
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.run_app_action(
                                                        move |app| app.run_plan_task(idx),
                                                        cx,
                                                    );
                                                })),
                                        )
                                },
                            )))
                        }),
                ),
        )
        .into_any_element()
}
