use super::{kbd_chip, kpi_card, page_header, soft_pill, subtle_card, surface_card};
use crate::app::AnkiView;
use crate::fsrs_engine::{self, BinaryRating, CardKind};
use crate::gui::markdown::{clean_context_prefix, encode_cloze_for_markdown, render_markdown_view};
use crate::gui::workspace::StudiaWorkspace;
use crate::i18n::Lang;
use chrono::Utc;
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, Sizable as _, StyledExt as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::Input,
    progress::Progress,
    scroll::ScrollableElement as _,
    switch::Switch,
    tab::{Tab, TabBar},
    v_flex,
};
use gpui_kit::{
    Context, InteractiveElement as _, IntoElement, ParentElement as _, StatefulInteractiveElement as _,
    Styled as _, Window, div, prelude::FluentBuilder as _, px,
};

fn render_anki_session(
    ws: &mut StudiaWorkspace,
    _window: &mut Window,
    cx: &mut Context<StudiaWorkspace>,
) -> impl IntoElement {
    let lang = ws.app.lang;
    let Some(session) = ws.app.anki_session.as_ref() else {
        return div().into_any_element();
    };
    let Some(card) = session.current().cloned() else {
        return div().into_any_element();
    };
    let total = session.cards.len();
    let pos = session.position;
    let revealed = session.revealed;
    let elapsed = session.elapsed_secs();
    let limit = card.card_type.speed_focus_limit_secs();
    let exceeded = session.speed_focus_exceeded();
    let again_count = session.again_count;
    let good_count = session.good_count;
    let can_undo = !session.history.is_empty();
    let busy = ws.app.is_busy();

    let speed_pct = ((elapsed as f32 / limit.max(1) as f32) * 100.0).clamp(0.0, 100.0);
    let session_pct = if total > 0 {
        (pos as f32 / total as f32) * 100.0
    } else {
        0.0
    };

    let context_badge = clean_context_prefix(&card.context_prefix);
    let front_source = encode_cloze_for_markdown(&card.front, revealed);
    let back_source = encode_cloze_for_markdown(&card.back, true);
    let extra_source = (!card.extra_context.trim().is_empty())
        .then(|| encode_cloze_for_markdown(card.extra_context.trim(), true));
    let mnemonic_source = card
        .mnemonic_hint
        .as_deref()
        .map(str::trim)
        .filter(|h| !h.is_empty())
        .map(|h| encode_cloze_for_markdown(h, true));

    let front_md = ws.card_front_md.render_text(&front_source, cx);
    let back_md = revealed.then(|| ws.card_back_md.render_text(&back_source, cx));
    let extra_md = if revealed {
        extra_source
            .as_deref()
            .map(|src| ws.card_extra_md.render_text(src, cx))
    } else {
        None
    };
    let mnemonic_md = if revealed {
        mnemonic_source
            .as_deref()
            .map(|src| ws.card_mnemonic_md.render_text(src, cx))
    } else {
        None
    };

    let (again_ivl, good_ivl) = fsrs_engine::preview_ratings(&card, Utc::now(), lang);
    let dark = cx.theme().is_dark();
    let type_label = match card.card_type {
        CardKind::Qa => "Q&A",
        CardKind::Cloze => "Cloze",
        CardKind::Contrastive => lang.pick("Karşılaştırma", "Contrastive"),
    };

    v_flex()
        .size_full()
        .child(
            div()
                .id("anki-session-scroll")
                .w_full()
                .flex_1()
                .min_h_0()
                .overflow_y_scrollbar()
                .px_6()
                .py_5()
                .child(
                    v_flex()
                        .max_w(px(780.))
                        .mx_auto()
                        .gap_4()
                // Header & Speed Focus Bar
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
                                        .gap_1p5()
                                        .flex_wrap()
                                        .child(soft_pill(type_label, cx.theme().primary, cx))
                                        .child(soft_pill(
                                            card.tag.clone(),
                                            cx.theme().muted_foreground,
                                            cx,
                                        ))
                                        .when(card.is_high_yield, |row| {
                                            row.child(soft_pill("High-Yield", cx.theme().info, cx))
                                        })
                                        .when(card.is_leech, |row| {
                                            row.child(soft_pill(
                                                lang.pick("Sülük Kart", "Leech"),
                                                cx.theme().danger,
                                                cx,
                                            ))
                                        }),
                                )
                                .child(
                                    h_flex()
                                        .flex_shrink_0()
                                        .items_center()
                                        .gap_2()
                                        .child(soft_pill(
                                            format!("✓ {good_count}"),
                                            cx.theme().success,
                                            cx,
                                        ))
                                        .child(soft_pill(
                                            format!("↻ {again_count}"),
                                            cx.theme().danger,
                                            cx,
                                        ))
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(cx.theme().muted_foreground)
                                                .child(format!("{}/{total}", pos + 1)),
                                        )
                                        .child(
                                            Button::new("anki-close-session")
                                                .xsmall()
                                                .outline()
                                                .icon(LucideIcon::X)
                                                .label(lang.pick("Çık (Esc)", "Exit (Esc)"))
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.app.close_anki_session();
                                                    cx.notify();
                                                })),
                                        ),
                                ),
                        )
                        .child(
                            Progress::new("anki-session-progress")
                                .value(session_pct)
                                .color(cx.theme().primary),
                        )
                        .child(
                            h_flex()
                                .items_center()
                                .gap_3()
                                .child(
                                    h_flex()
                                        .items_center()
                                        .gap_1()
                                        .child(Icon::new(LucideIcon::Clock).xsmall().text_color(
                                            if exceeded {
                                                cx.theme().danger
                                            } else {
                                                cx.theme().muted_foreground
                                            },
                                        ))
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(if exceeded {
                                                    cx.theme().danger
                                                } else {
                                                    cx.theme().muted_foreground
                                                })
                                                .child(match lang {
                                                    Lang::Tr => {
                                                        format!("Hız Odağı: {elapsed}s / {limit}s")
                                                    }
                                                    Lang::En => {
                                                        format!(
                                                            "Speed Focus: {elapsed}s / {limit}s"
                                                        )
                                                    }
                                                }),
                                        ),
                                )
                                .child(
                                    div().flex_1().child(
                                        Progress::new("anki-speed-focus-bar")
                                            .xsmall()
                                            .value(speed_pct)
                                            .color(if exceeded {
                                                cx.theme().danger
                                            } else {
                                                cx.theme().info
                                            }),
                                    ),
                                ),
                        ),
                )
                // Tactile Flashcard Stage
                .child(
                    surface_card(cx)
                        .p_5()
                        .gap_4()
                        .min_h(px(240.))
                        .justify_between()
                        .border_color(if card.is_leech {
                            cx.theme().warning.opacity(0.75)
                        } else if revealed {
                            cx.theme().primary.opacity(0.45)
                        } else {
                            cx.theme().border
                        })
                        .child(
                            v_flex()
                                .gap_4()
                                // Front Header Row: Micro-label + Clean Context Badge
                                .child(
                                    h_flex()
                                        .items_center()
                                        .justify_between()
                                        .gap_2()
                                        .flex_wrap()
                                        .child(
                                            h_flex()
                                                .items_center()
                                                .gap_2()
                                                .child(
                                                    div()
                                                        .size(px(7.))
                                                        .rounded_full()
                                                        .bg(if revealed {
                                                            cx.theme().success
                                                        } else {
                                                            cx.theme().primary
                                                        }),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_semibold()
                                                        .text_color(cx.theme().muted_foreground)
                                                        .child(lang.pick("ÖN YÜZ", "FRONT")),
                                                ),
                                        )
                                        .when(!context_badge.is_empty(), |row| {
                                            row.child(
                                                h_flex()
                                                    .items_center()
                                                    .gap_1p5()
                                                    .px_2p5()
                                                    .py_0p5()
                                                    .rounded_full()
                                                    .bg(cx.theme().secondary.opacity(if dark {
                                                        0.85
                                                    } else {
                                                        0.9
                                                    }))
                                                    .border_1()
                                                    .border_color(cx.theme().border)
                                                    .child(
                                                        Icon::new(LucideIcon::BookOpen)
                                                            .xsmall()
                                                            .text_color(cx.theme().primary),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_xs()
                                                            .font_medium()
                                                            .text_color(cx.theme().foreground)
                                                            .child(context_badge.clone()),
                                                    ),
                                            )
                                        }),
                                )
                                // Primary Card Prompt
                                .child(
                                    div()
                                        .py_2()
                                        .text_base()
                                        .text_color(cx.theme().foreground)
                                        .child(front_md),
                                )
                                // Revealed Answer + Structured Context & Mnemonic Blocks
                                .when_some(back_md, |card_view, md| {
                                    card_view
                                        .child(div().w_full().h(px(1.)).bg(cx.theme().border))
                                        .child(
                                            h_flex()
                                                .items_center()
                                                .gap_2()
                                                .child(
                                                    div()
                                                        .size(px(7.))
                                                        .rounded_full()
                                                        .bg(cx.theme().primary),
                                                )
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .font_semibold()
                                                        .text_color(cx.theme().primary)
                                                        .child(lang.pick("CEVAP", "ANSWER")),
                                                ),
                                        )
                                        .child(
                                            v_flex()
                                                .w_full()
                                                .px_4()
                                                .py_3()
                                                .rounded(cx.theme().radius)
                                                .bg(cx.theme().primary.opacity(if dark {
                                                    0.10
                                                } else {
                                                    0.06
                                                }))
                                                .border_1()
                                                .border_color(cx.theme().primary.opacity(if dark {
                                                    0.26
                                                } else {
                                                    0.18
                                                }))
                                                .border_l_2()
                                                .child(md),
                                        )
                                        .when_some(extra_md, |cv, ex| {
                                            cv.child(
                                                subtle_card(cx)
                                                    .px_4()
                                                    .py_3()
                                                    .gap_1p5()
                                                    .child(
                                                        h_flex()
                                                            .items_center()
                                                            .gap_1p5()
                                                            .child(
                                                                Icon::new(LucideIcon::BookOpen)
                                                                    .xsmall()
                                                                    .text_color(
                                                                        cx.theme().muted_foreground,
                                                                    ),
                                                            )
                                                            .child(
                                                                div()
                                                                    .text_xs()
                                                                    .font_semibold()
                                                                    .text_color(
                                                                        cx.theme().muted_foreground,
                                                                    )
                                                                    .child(lang.pick(
                                                                        "BAĞLAM & ÖRNEK",
                                                                        "CONTEXT & EXAMPLE",
                                                                    )),
                                                            ),
                                                    )
                                                    .child(ex),
                                            )
                                        })
                                        .when_some(mnemonic_md, |cv, mn| {
                                            cv.child(
                                                v_flex()
                                                    .w_full()
                                                    .px_4()
                                                    .py_3()
                                                    .gap_1p5()
                                                    .rounded(cx.theme().radius)
                                                    .bg(cx.theme().warning.opacity(if dark {
                                                        0.11
                                                    } else {
                                                        0.08
                                                    }))
                                                    .border_1()
                                                    .border_color(
                                                        cx.theme().warning.opacity(if dark {
                                                            0.34
                                                        } else {
                                                            0.25
                                                        }),
                                                    )
                                                    .child(
                                                        h_flex()
                                                            .items_center()
                                                            .gap_1p5()
                                                            .child(
                                                                Icon::new(LucideIcon::Sparkles)
                                                                    .xsmall()
                                                                    .text_color(cx.theme().warning),
                                                            )
                                                            .child(
                                                                div()
                                                                    .text_xs()
                                                                    .font_semibold()
                                                                    .text_color(cx.theme().warning)
                                                                    .child(lang.pick(
                                                                        "HAFIZA İPUCU",
                                                                        "MNEMONIC HOOK",
                                                                    )),
                                                            ),
                                                    )
                                                    .child(mn),
                                            )
                                        })
                                }),
                        )
                        .when(!revealed, |card_view| {
                            card_view.child(
                                h_flex()
                                    .pt_3()
                                    .border_t_1()
                                    .border_color(cx.theme().border.opacity(0.65))
                                    .items_center()
                                    .justify_center()
                                    .gap_2()
                                    .child(
                                        Icon::new(LucideIcon::Eye)
                                            .xsmall()
                                            .text_color(cx.theme().muted_foreground),
                                    )
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(lang.pick(
                                                "Hatırlamaya çalış, ardından Space ile cevabı aç.",
                                                "Try to recall first, then press Space to reveal.",
                                            )),
                                    ),
                            )
                        }),
                ),
                ),
        )
        // Pinned Rating Dock so Reveal / Again / Good are always reachable without scrolling
        .child(
            div()
                .w_full()
                .flex_shrink_0()
                .border_t_1()
                .border_color(cx.theme().border)
                .bg(cx.theme().title_bar)
                .px_6()
                .py_3()
                .child(
                    h_flex()
                        .w_full()
                        .max_w(px(780.))
                        .mx_auto()
                        .items_center()
                        .justify_center()
                        .gap_3()
                        .flex_wrap()
                        .when(!revealed, |row| {
                            row.child(
                                Button::new("anki-reveal-btn")
                                    .primary()
                                    .large()
                                    .icon(LucideIcon::Eye)
                                    .label(lang.pick("Cevabı Göster", "Reveal Answer"))
                                    .child(kbd_chip("Space", true, cx))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.app.reveal_anki_card();
                                        cx.notify();
                                    })),
                            )
                        })
                        .when(revealed, |row| {
                            row.child(
                                Button::new("anki-again-btn")
                                    .danger()
                                    .large()
                                    .icon(LucideIcon::RotateCcw)
                                    .label(match lang {
                                        Lang::Tr => format!("1 · Hatırlamadım ({again_ivl})"),
                                        Lang::En => format!("1 · Again ({again_ivl})"),
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.run_app_action(
                                            |app| app.rate_anki_card(BinaryRating::Again),
                                            cx,
                                        );
                                    })),
                            )
                            .child(
                                Button::new("anki-good-btn")
                                    .success()
                                    .large()
                                    .icon(LucideIcon::Check)
                                    .label(match lang {
                                        Lang::Tr => format!("2 · Hatırladım ({good_ivl})"),
                                        Lang::En => format!("2 · Good ({good_ivl})"),
                                    })
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.run_app_action(
                                            |app| app.rate_anki_card(BinaryRating::Good),
                                            cx,
                                        );
                                    })),
                            )
                            .when(card.is_leech, |r| {
                                r.child(
                                    Button::new("anki-repair-leech-btn")
                                        .warning()
                                        .large()
                                        .icon(LucideIcon::Sparkles)
                                        .label(lang.pick(
                                            "Sülüğü AI ile Onar (R)",
                                            "Repair Leech with AI (R)",
                                        ))
                                        .disabled(busy)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.run_app_action(
                                                |app| app.repair_current_leech(),
                                                cx,
                                            );
                                        })),
                                )
                            })
                        })
                        .when(can_undo, |row| {
                            row.child(
                                Button::new("anki-undo-btn")
                                    .outline()
                                    .large()
                                    .icon(LucideIcon::RotateCcw)
                                    .label(lang.pick("Geri Al", "Undo"))
                                    .child(kbd_chip("Z", false, cx))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.run_app_action(|app| app.undo_anki_rating(), cx);
                                    })),
                            )
                        }),
                ),
        )
        .into_any_element()
}

fn format_summary_duration(secs: u64) -> String {
    if secs < 60 {
        format!("{secs}s")
    } else {
        format!("{}m {:02}s", secs / 60, secs % 60)
    }
}

fn render_anki_summary(
    ws: &mut StudiaWorkspace,
    summary: &crate::app::AnkiSummary,
    cx: &mut Context<StudiaWorkspace>,
) -> impl IntoElement {
    let lang = ws.app.lang;
    let pct = summary.good * 100 / summary.total.max(1);
    let dur = format_summary_duration(summary.duration_secs);

    div()
        .id("anki-summary-scroll")
        .size_full()
        .overflow_y_scrollbar()
        .p_6()
        .child(
            v_flex()
                .max_w(px(780.))
                .mx_auto()
                .gap_5()
                .child(page_header(
                    LucideIcon::Check,
                    lang.pick("FSRS Oturumu Tamamlandı", "FSRS Session Complete"),
                    None,
                    cx,
                ))
                .child(
                    h_flex()
                        .gap_4()
                        .flex_wrap()
                        .child(kpi_card(
                            lang.pick("Çalışılan Kart", "Cards Reviewed"),
                            format!("{}", summary.total),
                            match lang {
                                Lang::Tr => {
                                    format!("✓ {} hatırladım · ↻ {} tekrar", summary.good, summary.again)
                                }
                                Lang::En => {
                                    format!("✓ {} good · ↻ {} again", summary.good, summary.again)
                                }
                            },
                            LucideIcon::Layers,
                            cx.theme().primary,
                            cx,
                        ))
                        .child(kpi_card(
                            lang.pick("Doğruluk", "Accuracy"),
                            format!("%{pct}"),
                            match lang {
                                Lang::Tr => format!("{}/{} doğru", summary.good, summary.total),
                                Lang::En => format!("{}/{} good", summary.good, summary.total),
                            },
                            LucideIcon::Check,
                            cx.theme().success,
                            cx,
                        ))
                        .child(kpi_card(
                            lang.pick("Toplam Süre", "Duration"),
                            dur,
                            match lang {
                                Lang::Tr => format!(
                                    "Kart başı ~{}s",
                                    summary.duration_secs / (summary.total.max(1) as u64)
                                ),
                                Lang::En => format!(
                                    "~{}s per card",
                                    summary.duration_secs / (summary.total.max(1) as u64)
                                ),
                            },
                            LucideIcon::Clock,
                            cx.theme().info,
                            cx,
                        )),
                )
                .when(!summary.slowest.is_empty(), |col| {
                    col.child(
                        surface_card(cx)
                            .p_5()
                            .gap_3()
                            .child(
                                div()
                                    .text_sm()
                                    .font_semibold()
                                    .text_color(cx.theme().foreground)
                                    .child(lang.pick("En Yavaş Kartlar", "Slowest Cards")),
                            )
                            .children(summary.slowest.iter().enumerate().map(
                                |(i, (front, secs))| {
                                    h_flex()
                                        .id(("summary-slow", i))
                                        .items_center()
                                        .justify_between()
                                        .gap_3()
                                        .py_1()
                                        .child(
                                            div()
                                                .flex_1()
                                                .text_sm()
                                                .text_color(cx.theme().foreground)
                                                .child(front.clone()),
                                        )
                                        .child(soft_pill(
                                            format!("{secs}s"),
                                            cx.theme().warning,
                                            cx,
                                        ))
                                },
                            )),
                    )
                })
                .when(!summary.new_leeches.is_empty(), |col| {
                    col.child(
                        surface_card(cx)
                            .p_5()
                            .gap_2()
                            .border_color(cx.theme().danger.opacity(0.6))
                            .child(
                                div()
                                    .text_sm()
                                    .font_semibold()
                                    .text_color(cx.theme().danger)
                                    .child(lang.pick(
                                        "Sülüğe Dönüşen Kartlar (3+ unutma)",
                                        "New Leech Cards (3+ lapses)",
                                    )),
                            )
                            .children(summary.new_leeches.iter().map(|front| {
                                div()
                                    .text_sm()
                                    .text_color(cx.theme().foreground)
                                    .child(format!("• {front}"))
                            })),
                    )
                })
                .child(
                    h_flex().justify_center().child(
                        Button::new("anki-summary-close-btn")
                            .primary()
                            .large()
                            .label(lang.pick("Genel Bakışa Dön", "Back to Overview"))
                            .child(kbd_chip("Esc", true, cx))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.app.close_anki_summary();
                                cx.notify();
                            })),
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
    if ws.app.anki_session.is_some() {
        return render_anki_session(ws, _window, cx).into_any_element();
    }
    if let Some(summary) = ws.app.anki_summary.clone() {
        return render_anki_summary(ws, &summary, cx).into_any_element();
    }

    let lang = ws.app.lang;
    let stats = ws.app.anki_stats.clone();
    let due_total = stats.due_learning + stats.due_reviews;
    let view = ws.app.anki_view;
    let selected_sub = match view {
        AnkiView::Overview => 0,
        AnkiView::Incubation => 1,
        AnkiView::Strategy => 2,
        AnkiView::Browse => 3,
    };
    let inc_count = ws.app.anki_incubation.len();
    let browse_query = ws.anki_browse_input.read(cx).value().to_string();
    if view == AnkiView::Browse && ws.app.anki_browse_query != browse_query {
        ws.app.anki_browse_query = browse_query;
        ws.app.anki_browse_idx = 0;
    }
    let browse_total = if view == AnkiView::Browse {
        ws.app.browse_filtered().len()
    } else {
        0
    };
    let browse_cards: Vec<fsrs_engine::Flashcard> = if view == AnkiView::Browse {
        ws.app.browse_filtered().into_iter().take(300).cloned().collect()
    } else {
        Vec::new()
    };
    let browse_idx = ws.app.anki_browse_idx.min(browse_cards.len().saturating_sub(1));
    let browse_input = ws.anki_browse_input.clone();
    let browse_all = ws.app.anki_browse.len();
    let browse_preview_md = browse_cards.get(browse_idx).map(|card| {
        let front_src = encode_cloze_for_markdown(&card.front, true);
        let back_src = encode_cloze_for_markdown(&card.back, true);
        (
            ws.inc_front_md.render_text(&front_src, cx),
            ws.inc_back_md.render_text(&back_src, cx),
        )
    });
    let notes_count = ws.app.anki_notes.len();
    let tags = ws.app.anki_tags.clone();
    let tag_idx = ws.app.anki_tag_idx;
    let high_yield_only = ws.app.anki_high_yield_only;
    let busy = ws.app.is_busy();
    let topic_input = ws.anki_topic_input.clone();
    let count_input = ws.anki_count_input.clone();
    let inc_cards = ws.app.anki_incubation.clone();
    let inc_idx = ws.app.anki_inc_idx;
    let notes = ws.app.anki_notes.clone();
    let inc_preview_md = (view == AnkiView::Incubation)
        .then(|| inc_cards.get(inc_idx))
        .flatten()
        .map(|card| {
            let front_src = encode_cloze_for_markdown(&card.front, true);
            let back_src = encode_cloze_for_markdown(&card.back, true);
            (
                ws.inc_front_md.render_text(&front_src, cx),
                ws.inc_back_md.render_text(&back_src, cx),
            )
        });

    div()
        .id("anki-studio-scroll")
        .size_full()
        .overflow_y_scrollbar()
        .p_6()
        .child(
            v_flex()
                .max_w(px(1060.))
                .mx_auto()
                .gap_5()
                // Header + Sub-View Segmented TabBar
                .child(
                    h_flex()
                        .items_center()
                        .justify_between()
                        .gap_3()
                        .flex_wrap()
                        .child(page_header(
                            LucideIcon::Layers,
                            lang.pick("FSRS-7 Kart Stüdyosu", "FSRS-7 Flashcard Studio"),
                            None,
                            cx,
                        ))
                        .child(
                            TabBar::new("anki-sub-tabs")
                                .segmented()
                                .selected_index(selected_sub)
                                .children([
                                    Tab::new().label(lang.pick("Genel Bakış", "Overview")),
                                    Tab::new().label(match lang {
                                        Lang::Tr => format!("Kuluçka ({inc_count})"),
                                        Lang::En => format!("Incubation ({inc_count})"),
                                    }),
                                    Tab::new().label(match lang {
                                        Lang::Tr => format!("Strateji Defteri ({notes_count})"),
                                        Lang::En => format!("Strategy Sheet ({notes_count})"),
                                    }),
                                    Tab::new().label(lang.pick("Tarayıcı", "Browser")),
                                ])
                                .on_click(cx.listener(|this, idx, _, cx| {
                                    let next = match *idx {
                                        1 => AnkiView::Incubation,
                                        2 => AnkiView::Strategy,
                                        3 => AnkiView::Browse,
                                        _ => AnkiView::Overview,
                                    };
                                    this.app.set_anki_view(next);
                                    cx.notify();
                                })),
                        ),
                )
                .when(view == AnkiView::Overview, |col| {
                    col.child(
                        h_flex()
                            .gap_4()
                            .flex_wrap()
                            .child(kpi_card(
                                lang.pick("Vadesi Gelen", "Due Now"),
                                format!("{due_total}"),
                                match lang {
                                    Lang::Tr => format!(
                                        "{} öğrenme · {} tekrar",
                                        stats.due_learning, stats.due_reviews
                                    ),
                                    Lang::En => format!(
                                        "{} learning · {} review",
                                        stats.due_learning, stats.due_reviews
                                    ),
                                },
                                LucideIcon::Clock,
                                cx.theme().warning,
                                cx,
                            ))
                            .child(kpi_card(
                                lang.pick("Aktif Havuz", "Active Deck"),
                                format!("{}", stats.total_active),
                                match lang {
                                    Lang::Tr => format!("Ort. kararlılık: {:.1}g", stats.avg_stability),
                                    Lang::En => format!("Avg stability: {:.1}d", stats.avg_stability),
                                },
                                LucideIcon::Layers,
                                cx.theme().primary,
                                cx,
                            ))
                            .child(kpi_card(
                                lang.pick("Yeni Kota", "New Quota"),
                                format!("{}", stats.new_remaining_today),
                                match lang {
                                    Lang::Tr => format!("Toplam {} yeni kart", stats.new_total),
                                    Lang::En => format!("{} total new cards", stats.new_total),
                                },
                                LucideIcon::Sparkles,
                                cx.theme().info,
                                cx,
                            ))
                            .child(kpi_card(
                                lang.pick("Sülük Kartlar", "Leech Cards"),
                                format!("{}", stats.leech_count),
                                lang.pick("3+ kez unutulanlar", "3+ lapses"),
                                LucideIcon::TriangleAlert,
                                cx.theme().danger,
                                cx,
                            ))
                            .child(kpi_card(
                                lang.pick("7 Gün Tahmini", "7-Day Forecast"),
                                format!("{}", stats.forecast.iter().sum::<usize>()),
                                stats
                                    .forecast
                                    .iter()
                                    .map(|n| n.to_string())
                                    .collect::<Vec<_>>()
                                    .join(" · "),
                                LucideIcon::Clock,
                                cx.theme().success,
                                cx,
                            )),
                    )
                    // Study & Filter Deck Controls
                    .child(
                        surface_card(cx)
                            .p_5()
                            .child(
                                h_flex()
                                    .items_center()
                                    .justify_between()
                                    .gap_3()
                                    .flex_wrap()
                                    .child(
                                        h_flex()
                                            .items_center()
                                            .gap_3()
                                            .flex_wrap()
                                            .child(
                                                Button::new("anki-start-study-btn")
                                                    .primary()
                                                    .large()
                                                    .icon(LucideIcon::Play)
                                                    .label(lang.pick(
                                                        "2-Buton FSRS Çalışmasını Başlat",
                                                        "Start 2-Button FSRS Review",
                                                    ))
                                                    .disabled(busy)
                                                    .on_click(cx.listener(|this, _, _, cx| {
                                                        this.run_app_action(
                                                            |app| app.start_anki_review(),
                                                            cx,
                                                        );
                                                    })),
                                            )
                                            .child(
                                                Switch::new("anki-high-yield-switch")
                                                    .checked(high_yield_only)
                                                    .label(lang.pick(
                                                        "Yalnızca High-Yield",
                                                        "High-Yield Only",
                                                    ))
                                                    .on_change(cx.listener(|this, _, _, cx| {
                                                        this.app.toggle_anki_high_yield();
                                                        cx.notify();
                                                    })),
                                            ),
                                    )
                                    .child(
                                        Button::new("anki-export-btn")
                                            .outline()
                                            .flex_shrink_0()
                                            .icon(LucideIcon::Copy)
                                            .label(lang.pick("Anki Dışa Aktar (.txt)", "Export Anki (.txt)"))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.run_app_action(
                                                    |app| app.export_anki_cards(),
                                                    cx,
                                                );
                                            })),
                                    ),
                            )
                            .when(!tags.is_empty(), |card| {
                                card.child(
                                    h_flex()
                                        .gap_1p5()
                                        .flex_wrap()
                                        .child(
                                            Button::new("anki-tag-all")
                                                .xsmall()
                                                .map(|b| {
                                                    if tag_idx == 0 {
                                                        b.primary()
                                                    } else {
                                                        b.outline()
                                                    }
                                                })
                                                .label(lang.pick("Tümü", "All"))
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.app.set_anki_tag_index(0);
                                                    cx.notify();
                                                })),
                                        )
                                        .children(tags.into_iter().enumerate().map(|(i, t)| {
                                            let idx = i + 1;
                                            let active = tag_idx == idx;
                                            Button::new(("anki-tag-pill", idx))
                                                .xsmall()
                                                .map(|b| if active { b.primary() } else { b.outline() })
                                                .label(format!("{} ({}/{})", t.tag, t.due, t.total))
                                                .on_click(cx.listener(move |this, _, _, cx| {
                                                    this.app.set_anki_tag_index(idx);
                                                    cx.notify();
                                                }))
                                        })),
                                )
                            }),
                    )
                    // Inline AI Card Generator
                    .child(
                        surface_card(cx)
                            .child(
                                div()
                                    .text_sm()
                                    .font_semibold()
                                    .text_color(cx.theme().foreground)
                                    .child(lang.pick(
                                        "AI ile FSRS Kartları Üret",
                                        "Generate AI FSRS Flashcards",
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
                                            .child(Input::new(&topic_input).id("anki-topic-input")),
                                    )
                                    .child(
                                        div()
                                            .w(px(90.))
                                            .child(Input::new(&count_input).id("anki-count-input")),
                                    )
                                    .child(
                                        Button::new("anki-gen-btn")
                                            .primary()
                                            .icon(LucideIcon::Sparkles)
                                            .label(lang.pick("Kart Üret", "Generate Cards"))
                                            .disabled(busy)
                                            .on_click(cx.listener(|this, _, window, cx| {
                                                this.submit_generate_flashcards(window, cx);
                                            })),
                                    ),
                            ),
                    )
                })
                .when(view == AnkiView::Incubation, |col| {
                    col.when(inc_cards.is_empty(), |c| {
                        c.child(
                            surface_card(cx).p_6().items_center().child(
                                div()
                                    .text_sm()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(lang.pick(
                                        "Kuluçka havuzunda onay bekleyen kart yok. Cuotiben hata analizi buraya yeni kartlar önerir.",
                                        "No cards pending in Incubation. Cuotiben mistake analyses propose targeted cards here.",
                                    )),
                            ),
                        )
                    })
                    .when_some(
                        inc_cards.get(inc_idx).cloned().zip(inc_preview_md),
                        |c, (card, (inc_front_md, inc_back_md))| {
                            let total_inc = inc_cards.len();
                            let inc_ctx = clean_context_prefix(&card.context_prefix);
                            let inc_type = match card.card_type {
                                CardKind::Qa => "Q&A",
                                CardKind::Cloze => "Cloze",
                                CardKind::Contrastive => lang.pick("Karşılaştırma", "Contrastive"),
                            };
                            let inc_extra = (!card.extra_context.trim().is_empty())
                                .then(|| encode_cloze_for_markdown(card.extra_context.trim(), true));
                        c.child(
                            surface_card(cx)
                                .p_5()
                                .child(
                                    h_flex()
                                        .items_center()
                                        .justify_between()
                                        .gap_2()
                                        .flex_wrap()
                                        .child(
                                            h_flex()
                                                .gap_2()
                                                .items_center()
                                                .flex_wrap()
                                                .child(soft_pill(inc_type, cx.theme().primary, cx))
                                                .child(soft_pill(card.tag.clone(), cx.theme().info, cx))
                                                .when(!inc_ctx.is_empty(), |r| {
                                                    r.child(soft_pill(
                                                        inc_ctx,
                                                        cx.theme().muted_foreground,
                                                        cx,
                                                    ))
                                                })
                                                .child(
                                                    div()
                                                        .text_xs()
                                                        .text_color(cx.theme().muted_foreground)
                                                        .child(format!("{}/{total_inc}", inc_idx + 1)),
                                                ),
                                        )
                                        .child(
                                            h_flex()
                                                .gap_2()
                                                .child(
                                                    Button::new("inc-prev")
                                                        .small()
                                                        .outline()
                                                        .icon(LucideIcon::ChevronLeft)
                                                        .disabled(total_inc <= 1)
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            let len = this.app.anki_incubation.len();
                                                            if len > 0 {
                                                                let next = (this.app.anki_inc_idx + len - 1) % len;
                                                                this.app.select_incubation(next);
                                                                cx.notify();
                                                            }
                                                        })),
                                                )
                                                .child(
                                                    Button::new("inc-next")
                                                        .small()
                                                        .outline()
                                                        .icon(LucideIcon::ChevronRight)
                                                        .disabled(total_inc <= 1)
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            let len = this.app.anki_incubation.len();
                                                            if len > 0 {
                                                                let next = (this.app.anki_inc_idx + 1) % len;
                                                                this.app.select_incubation(next);
                                                                cx.notify();
                                                            }
                                                        })),
                                                ),
                                        ),
                                )
                                .child(
                                    subtle_card(cx)
                                        .p_4()
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_semibold()
                                                .text_color(cx.theme().muted_foreground)
                                                .child(lang.pick("ÖN YÜZ", "FRONT")),
                                        )
                                        .child(inc_front_md),
                                )
                                .child(
                                    subtle_card(cx)
                                        .p_4()
                                        .child(
                                            div()
                                                .text_xs()
                                                .font_semibold()
                                                .text_color(cx.theme().primary)
                                                .child(lang.pick("ARKA YÜZ", "BACK")),
                                        )
                                        .child(inc_back_md)
                                        .when_some(inc_extra, |box_el, extra| {
                                            box_el
                                                .child(
                                                    div()
                                                        .w_full()
                                                        .h(px(1.))
                                                        .my_1()
                                                        .bg(cx.theme().border),
                                                )
                                                .child(render_markdown_view(
                                                    ("inc-extra-md", inc_idx),
                                                    &extra,
                                                    true,
                                                ))
                                        }),
                                )
                                .child(
                                    h_flex()
                                        .justify_end()
                                        .gap_2()
                                        .child(
                                            Button::new("inc-reject-btn")
                                                .danger()
                                                .outline()
                                                .icon(LucideIcon::Trash)
                                                .label(lang.pick("Reddet", "Reject"))
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.run_app_action(
                                                        |app| app.reject_incubation(),
                                                        cx,
                                                    );
                                                })),
                                        )
                                        .child(
                                            Button::new("inc-approve-btn")
                                                .success()
                                                .icon(LucideIcon::Check)
                                                .label(lang.pick(
                                                    "Aktif FSRS Havuzuna Onayla",
                                                    "Approve to Active Deck",
                                                ))
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.run_app_action(
                                                        |app| app.approve_incubation(),
                                                        cx,
                                                    );
                                                })),
                                        ),
                                ),
                        )
                    })
                })
                .when(view == AnkiView::Browse, |col| {
                    col.child(
                        surface_card(cx)
                            .p_4()
                            .gap_2()
                            .child(Input::new(&browse_input).id("anki-browse-input"))
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(match lang {
                                        Lang::Tr => format!(
                                            "{browse_total} / {browse_all} kart (en fazla 300 gösterilir)"
                                        ),
                                        Lang::En => format!(
                                            "{browse_total} / {browse_all} cards (showing up to 300)"
                                        ),
                                    }),
                            ),
                    )
                    .when(browse_cards.is_empty(), |c| {
                        c.child(
                            surface_card(cx).p_6().items_center().child(
                                div()
                                    .text_sm()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(lang.pick("Eşleşen kart yok.", "No matching cards.")),
                            ),
                        )
                    })
                    .when_some(
                        browse_cards.get(browse_idx).cloned().zip(browse_preview_md),
                        |c, (card, (front_md, back_md))| {
                            c.child(
                                surface_card(cx)
                                    .p_5()
                                    .gap_3()
                                    .child(
                                        h_flex()
                                            .gap_2()
                                            .items_center()
                                            .flex_wrap()
                                            .child(soft_pill(
                                                card.status.as_str().to_string(),
                                                cx.theme().primary,
                                                cx,
                                            ))
                                            .child(soft_pill(card.tag.clone(), cx.theme().info, cx))
                                            .when(card.is_leech, |r| {
                                                r.child(soft_pill(
                                                    lang.pick("Sülük Kart", "Leech"),
                                                    cx.theme().danger,
                                                    cx,
                                                ))
                                            })
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(cx.theme().muted_foreground)
                                                    .child(format!(
                                                        "reps {} · lapses {} · {}/{}",
                                                        card.reps,
                                                        card.lapses,
                                                        browse_idx + 1,
                                                        browse_cards.len()
                                                    )),
                                            ),
                                    )
                                    .child(div().text_base().child(front_md))
                                    .child(div().w_full().h(px(1.)).bg(cx.theme().border))
                                    .child(div().text_base().child(back_md)),
                            )
                        },
                    )
                    .child(
                        surface_card(cx).p_2().gap_0p5().children(
                            browse_cards.iter().enumerate().map(|(i, card)| {
                                let front: String =
                                    card.front.replace('\n', " ").chars().take(110).collect();
                                div()
                                    .id(("browse-row", i))
                                    .px_3()
                                    .py_1p5()
                                    .rounded_md()
                                    .cursor_pointer()
                                    .text_sm()
                                    .when(i == browse_idx, |r| r.bg(cx.theme().secondary))
                                    .hover(|r| r.bg(cx.theme().secondary.opacity(0.7)))
                                    .on_click(cx.listener(move |this, _, _, cx| {
                                        this.app.anki_browse_idx = i;
                                        cx.notify();
                                    }))
                                    .child(front)
                            }),
                        ),
                    )
                })
                .when(view == AnkiView::Strategy, |col| {
                    col.when(notes.is_empty(), |c| {
                        c.child(
                            surface_card(cx).p_6().items_center().child(
                                div()
                                    .text_sm()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(lang.pick(
                                        "Sınav Tekniği Defterinde henüz not yok. Quiz veya Denemede yanlış yaptığın soruda Cuotiben'i çalıştırabilirsin.",
                                        "No strategy notes yet. Run Cuotiben on a missed question to capture exam-technique insights.",
                                    )),
                            ),
                        )
                    })
                    .children(notes.into_iter().enumerate().map(|(idx, note)| {
                        surface_card(cx)
                            .id(("strategy-note", idx))
                            .child(
                                h_flex()
                                    .items_center()
                                    .justify_between()
                                    .child(soft_pill(note.tag, cx.theme().info, cx))
                                    .child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(note.created_at.format("%Y-%m-%d").to_string()),
                                    ),
                            )
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(cx.theme().foreground)
                                    .child(render_markdown_view(
                                        ("strategy-note-md", idx),
                                        &note.note,
                                        true,
                                    )),
                            )
                    }))
                }),
        )
        .into_any_element()
}
