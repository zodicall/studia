use super::{soft_pill, subtle_card, surface_card};
use crate::app::CoachReply;
use crate::gui::workspace::StudiaWorkspace;
use crate::i18n::Lang;
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, Sizable as _, StyledExt as _,
    button::{Button, ButtonVariants as _},
    h_flex,
    input::Input,
    resizable::{h_resizable, resizable_panel},
    scroll::ScrollableElement as _,
    switch::Switch,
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
    let busy = ws.app.is_busy();
    let needs_notebook = ws.app.needs_notebooklm_binding();

    if ws.app.plan_chat.is_none() {
        return div()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .p_6()
            .child(
                surface_card(cx)
                    .w_full()
                    .max_w(px(580.))
                    .p_6()
                    .items_center()
                    .gap_4()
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
                                Icon::new(LucideIcon::Calendar)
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
                            .child(lang.pick("Çalışma Planı Stüdyosu", "AI Study Plan Studio")),
                    )
                    .child(
                        div()
                            .text_sm()
                            .text_center()
                            .text_color(cx.theme().muted_foreground)
                            .child(lang.pick(
                                "AI danışmanla hedef süreni, günlük temponu ve zayıf konularını konuş; canlı taslak planı sağ panelde anında önizle ve course.json'a kaydet.",
                                "Collaborate with the AI planner on your target date, pace, and weak areas — preview the live schedule draft side by side and save to course.json.",
                            )),
                    )
                    .child(
                        h_flex()
                            .gap_3()
                            .flex_wrap()
                            .justify_center()
                            .child(
                                Button::new("plan-studio-start-btn")
                                    .primary()
                                    .icon(LucideIcon::Sparkles)
                                    .label(if needs_notebook {
                                        lang.pick("NotebookLM Defteri Seç", "Choose a NotebookLM Notebook")
                                    } else {
                                        lang.pick("AI Plan Tartışmasını Başlat", "Start AI Plan Discussion")
                                    })
                                    .disabled(busy)
                                    .on_click(cx.listener(move |this, _, window, cx| {
                                        if needs_notebook {
                                            this.open_ai_settings_dialog(window, cx);
                                        } else {
                                            this.run_app_action(|app| app.open_plan_studio_ai(), cx);
                                        }
                                    })),
                            )
                            .child(
                                Button::new("plan-studio-manual-btn")
                                    .outline()
                                    .icon(LucideIcon::Settings)
                                    .label(lang.pick(
                                        "Elle Plan Düzenleyici",
                                        "Manual Plan Editor",
                                    ))
                                    .on_click(cx.listener(|this, _, window, cx| {
                                        this.open_plan_editor_dialog(window, cx);
                                    })),
                            ),
                    ),
            )
            .into_any_element();
    }

    let Some(chat) = ws.app.plan_chat.as_ref() else {
        return div().into_any_element();
    };
    let turns = chat.turns.clone();
    let draft = chat.draft.clone();
    let draft_day = chat.draft_day;
    let auto_start = chat.auto_start;
    let plan_input = ws.plan_chat_input.clone();

    div()
        .size_full()
        .p_4()
        .child(
            h_resizable("plan-studio-split")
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
                                                    Icon::new(LucideIcon::Sparkles)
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
                                                        .child(lang.pick(
                                                            "Plan Danışmanı",
                                                            "AI Plan Advisor",
                                                        )),
                                                ),
                                        )
                                        .child(
                                            h_flex()
                                                .flex_shrink_0()
                                                .gap_1p5()
                                                .child(
                                                    Button::new("plan-studio-reset")
                                                        .xsmall()
                                                        .outline()
                                                        .icon(LucideIcon::RotateCcw)
                                                        .label(lang.pick("Sıfırla", "Reset"))
                                                        .disabled(busy)
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.run_app_action(
                                                                |app| app.reset_plan_studio_ai(),
                                                                cx,
                                                            );
                                                        })),
                                                )
                                                .child(
                                                    Button::new("plan-studio-close")
                                                        .xsmall()
                                                        .ghost()
                                                        .icon(LucideIcon::X)
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.app.close_plan_studio();
                                                            cx.notify();
                                                        })),
                                                ),
                                        ),
                                )
                                .child(
                                    div()
                                        .id("plan-chat-scroll")
                                        .flex_1()
                                        .min_h_0()
                                        .overflow_y_scrollbar()
                                        .pr_2()
                                        .child(v_flex().gap_3().children(
                                            turns.into_iter().enumerate().map(|(idx, turn)| {
                                                let reply_text = match turn.reply {
                                                    CoachReply::Waiting => lang
                                                        .pick(
                                                            "Plan danışmanı yazıyor…",
                                                            "Planner is thinking…",
                                                        )
                                                        .to_string(),
                                                    CoachReply::Answer(ans) => ans,
                                                    CoachReply::Failed(msg) => msg.to_string(),
                                                };
                                                v_flex()
                                                    .id(("plan-turn", idx))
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
                                                            .child(reply_text),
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
                                                .child(Input::new(&plan_input).id("plan-chat-input")),
                                        )
                                        .child(
                                            Button::new("plan-chat-send")
                                                .primary()
                                                .icon(LucideIcon::SendHorizontal)
                                                .disabled(busy)
                                                .on_click(cx.listener(|this, _, window, cx| {
                                                    this.submit_plan_chat(window, cx);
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
                                    h_flex()
                                        .items_center()
                                        .justify_between()
                                        .gap_2()
                                        .flex_wrap()
                                        .pb_2()
                                        .border_b_1()
                                        .border_color(cx.theme().border)
                                        .child(
                                            div()
                                                .text_sm()
                                                .font_bold()
                                                .text_color(cx.theme().foreground)
                                                .child(lang.pick(
                                                    "Canlı Taslak Önizleme",
                                                    "Live Draft Preview",
                                                )),
                                        )
                                        .child(
                                            Switch::new("plan-auto-start")
                                                .checked(auto_start)
                                                .label(lang.pick(
                                                    "Bugünden başlat",
                                                    "Start today",
                                                ))
                                                .on_change(cx.listener(|this, _, _, cx| {
                                                    this.app.toggle_plan_auto_start();
                                                    cx.notify();
                                                })),
                                        ),
                                )
                                .child(
                                    div()
                                        .id("plan-draft-scroll")
                                        .flex_1()
                                        .min_h_0()
                                        .overflow_y_scrollbar()
                                        .child(
                                            v_flex()
                                                .gap_3()
                                                .when(draft.is_none(), |c| {
                                                    c.p_4().child(
                                                        div()
                                                            .text_xs()
                                                            .text_color(cx.theme().muted_foreground)
                                                            .child(lang.pick(
                                                                "Sohbette hedeflerini paylaştığında taslak günler burada belirecek.",
                                                                "Once you share your goals in chat, generated plan days will appear here.",
                                                            )),
                                                    )
                                                })
                                                .when_some(draft.as_ref(), |c, days| {
                                                    let len = days.len();
                                                    let cur = draft_day.min(len.saturating_sub(1));
                                                    c.when_some(days.get(cur), |col, day| {
                                                        col.child(
                                                            h_flex()
                                                                .items_center()
                                                                .justify_between()
                                                                .gap_2()
                                                                .child(
                                                                    div()
                                                                        .flex_1()
                                                                        .min_w_0()
                                                                        .text_sm()
                                                                        .font_semibold()
                                                                        .text_color(cx.theme().foreground)
                                                                        .truncate()
                                                                        .child(match lang {
                                                                            Lang::Tr => format!(
                                                                                "Gün {}/{len} · {}",
                                                                                day.day, day.title
                                                                            ),
                                                                            Lang::En => format!(
                                                                                "Day {}/{len} · {}",
                                                                                day.day, day.title
                                                                            ),
                                                                        }),
                                                                )
                                                                .child(
                                                                    h_flex()
                                                                        .flex_shrink_0()
                                                                        .gap_1()
                                                                        .child(
                                                                            Button::new("draft-prev")
                                                                                .xsmall()
                                                                                .outline()
                                                                                .icon(LucideIcon::ChevronLeft)
                                                                                .on_click(cx.listener(|this, _, _, cx| {
                                                                                    this.app.step_draft_day(-1);
                                                                                    cx.notify();
                                                                                })),
                                                                        )
                                                                        .child(
                                                                            Button::new("draft-next")
                                                                                .xsmall()
                                                                                .outline()
                                                                                .icon(LucideIcon::ChevronRight)
                                                                                .on_click(cx.listener(|this, _, _, cx| {
                                                                                    this.app.step_draft_day(1);
                                                                                    cx.notify();
                                                                                })),
                                                                        ),
                                                                ),
                                                        )
                                                        .children(day.tasks.iter().enumerate().map(
                                                            |(idx, t)| {
                                                                subtle_card(cx)
                                                                    .id(("draft-task", idx))
                                                                    .when(!t.command.is_empty(), |card| {
                                                                        card.child(
                                                                            h_flex().child(soft_pill(
                                                                                t.command.clone(),
                                                                                cx.theme().primary,
                                                                                cx,
                                                                            )),
                                                                        )
                                                                    })
                                                                    .child(
                                                                        div()
                                                                            .text_sm()
                                                                            .text_color(cx.theme().foreground)
                                                                            .child(t.label.clone()),
                                                                    )
                                                            },
                                                        ))
                                                    })
                                                }),
                                        ),
                                )
                                .child(
                                    h_flex()
                                        .justify_between()
                                        .gap_2()
                                        .flex_wrap()
                                        .child(
                                            Button::new("plan-draft-manual")
                                                .outline()
                                                .icon(LucideIcon::Settings)
                                                .label(lang.pick("Elle Düzenle", "Manual Editor"))
                                                .on_click(cx.listener(|this, _, window, cx| {
                                                    this.open_plan_editor_dialog(window, cx);
                                                })),
                                        )
                                        .child(
                                            Button::new("plan-draft-save")
                                                .primary()
                                                .icon(LucideIcon::Check)
                                                .label(lang.pick("Taslağı Kaydet", "Save Draft"))
                                                .disabled(busy || draft.as_ref().is_none_or(|d| d.is_empty()))
                                                .on_click(cx.listener(|this, _, _, cx| {
                                                    this.run_app_action(
                                                        |app| app.apply_plan_draft(),
                                                        cx,
                                                    );
                                                })),
                                        ),
                                ),
                        ),
                ),
        )
        .into_any_element()
}
