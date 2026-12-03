use super::{kpi_card, page_header, soft_pill, subtle_card, surface_card};
use crate::gui::workspace::StudiaWorkspace;
use crate::i18n::Lang;
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, Sizable as _, StyledExt as _,
    button::{Button, ButtonVariants as _},
    chart::BarChart,
    h_flex,
    progress::{Progress, ProgressCircle},
    scroll::ScrollableElement as _,
    v_flex,
};
use gpui_kit::{
    Context, Corners, InteractiveElement as _, IntoElement, ParentElement as _, Styled as _,
    Window, div, linear_color_stop, prelude::FluentBuilder as _, px,
};

#[derive(Clone)]
struct DailyPoint {
    day: String,
    pct: f64,
    correct: i64,
    total: i64,
}

pub fn render(
    ws: &mut StudiaWorkspace,
    _window: &mut Window,
    cx: &mut Context<StudiaWorkspace>,
) -> impl IntoElement {
    let lang = ws.app.lang;
    let total_questions: i64 = ws.app.subjects.iter().map(|s| s.questions).sum();
    let total_due: i64 = ws.app.subjects.iter().map(|s| s.due).sum();
    let total_correct: i64 = ws.app.accuracy.iter().map(|(_, c, _)| *c).sum();
    let total_answered: i64 = ws.app.accuracy.iter().map(|(_, _, t)| *t).sum();
    let overall_pct = if total_answered > 0 {
        (total_correct as f32 / total_answered as f32) * 100.0
    } else {
        0.0
    };
    let fsrs_due = ws.app.anki_stats.due_learning + ws.app.anki_stats.due_reviews;

    let daily_points: Vec<DailyPoint> = ws
        .app
        .daily
        .iter()
        .map(|(day, c, t)| {
            let short_day = day.get(5..).unwrap_or(day).to_string();
            let pct = if *t > 0 {
                (*c as f64 / *t as f64) * 100.0
            } else {
                0.0
            };
            DailyPoint {
                day: short_day,
                pct,
                correct: *c,
                total: *t,
            }
        })
        .collect();

    let accuracy_rows = ws.app.accuracy.clone();
    let weakest = ws.app.weakest.clone();
    let recent_sessions: Vec<(String, String, i64, i64, f64, String)> = ws
        .app
        .stats
        .iter()
        .take(10)
        .map(|s| {
            (
                s.subject.clone(),
                s.topic.clone(),
                s.correct,
                s.total,
                s.minutes,
                s.ended.format("%m-%d %H:%M").to_string(),
            )
        })
        .collect();
    let busy = ws.app.is_busy();
    let primary_color = cx.theme().primary;

    div()
        .id("stats-dashboard-scroll")
        .size_full()
        .overflow_y_scrollbar()
        .p_6()
        .child(
            v_flex()
                .max_w(px(1100.))
                .mx_auto()
                .gap_5()
                .child(page_header(
                    LucideIcon::ChartPie,
                    lang.pick("Çalışma Analitiği", "Study Analytics"),
                    None,
                    cx,
                ))
                // KPI Row
                .child(
                    h_flex()
                        .gap_4()
                        .flex_wrap()
                        .child(kpi_card(
                            lang.pick("Genel Başarı", "Overall Accuracy"),
                            format!("{overall_pct:.0}%"),
                            format!("{total_correct}/{total_answered}"),
                            LucideIcon::Trophy,
                            cx.theme().success,
                            cx,
                        ))
                        .child(kpi_card(
                            lang.pick("Soru Havuzu", "Question Bank"),
                            format!("{total_questions}"),
                            match lang {
                                Lang::Tr => format!("{} ders", ws.app.subjects.len()),
                                Lang::En => format!("{} courses", ws.app.subjects.len()),
                            },
                            LucideIcon::BookOpen,
                            cx.theme().primary,
                            cx,
                        ))
                        .child(kpi_card(
                            lang.pick("Tekrar Bekleyen", "Reviews Due"),
                            format!("{total_due}"),
                            lang.pick("Leitner kuyruğu", "Leitner queue"),
                            LucideIcon::RotateCcw,
                            cx.theme().warning,
                            cx,
                        ))
                        .child(kpi_card(
                            lang.pick("FSRS Kartlar", "FSRS Cards"),
                            format!("{fsrs_due}"),
                            match lang {
                                Lang::Tr => format!("{} aktif kart", ws.app.anki_stats.total_active),
                                Lang::En => format!("{} active cards", ws.app.anki_stats.total_active),
                            },
                            LucideIcon::Layers,
                            cx.theme().info,
                            cx,
                        )),
                )
                // 7-Day Performance BarChart
                .child(
                    surface_card(cx)
                        .p_5()
                        .child(
                            h_flex()
                                .items_center()
                                .justify_between()
                                .child(
                                    h_flex()
                                        .items_center()
                                        .gap_2()
                                        .child(
                                            Icon::new(LucideIcon::ChartPie)
                                                .small()
                                                .text_color(cx.theme().primary),
                                        )
                                        .child(
                                            div()
                                                .text_base()
                                                .font_bold()
                                                .text_color(cx.theme().foreground)
                                                .child(lang.pick(
                                                    "Son 7 Gün Başarı Grafiği (%)",
                                                    "Last 7 Days Accuracy (%)",
                                                )),
                                        ),
                                )
                                .child(
                                    ProgressCircle::new("stats-overall-ring")
                                        .size(px(42.))
                                        .value(overall_pct)
                                        .color(cx.theme().primary)
                                        .child(
                                            div()
                                                .text_size(px(10.))
                                                .font_bold()
                                                .text_color(cx.theme().foreground)
                                                .child(format!("{overall_pct:.0}%")),
                                        ),
                                ),
                        )
                        .when(daily_points.is_empty(), |c| {
                            c.child(
                                div()
                                    .h(px(160.))
                                    .flex()
                                    .items_center()
                                    .justify_center()
                                    .text_sm()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(lang.pick(
                                        "Grafik için henüz son 7 güne ait soru çözümü yok.",
                                        "No question activity recorded in the last 7 days yet.",
                                    )),
                            )
                        })
                        .when(!daily_points.is_empty(), |c| {
                            c.child(
                                div().h(px(230.)).w_full().child(
                                    BarChart::new(daily_points)
                                        .id("stats-daily-bar-chart")
                                        .band(|d| d.day.clone())
                                        .value(|d| d.pct)
                                        .label(|d| {
                                            if d.total > 0 {
                                                format!("{:.0}%", d.pct)
                                            } else {
                                                String::new()
                                            }
                                        })
                                        .tooltip_value(|d, v| {
                                            format!("{:.0}% ({}/{})", v, d.correct, d.total).into()
                                        })
                                        .fill_gradient(move |_, _, _| {
                                            [
                                                linear_color_stop(primary_color.opacity(0.35), 0.0),
                                                linear_color_stop(primary_color, 1.0),
                                            ]
                                        })
                                        .corner_radii(Corners::all(px(6.)))
                                        .grid(true),
                                ),
                            )
                        }),
                )
                // Course Accuracy & Weakest Topics Spotlight
                .child(
                    h_flex()
                        .gap_4()
                        .items_start()
                        .flex_wrap()
                        .child(
                            surface_card(cx)
                                .flex_1()
                                .min_w(px(300.))
                                .child(
                                    div()
                                        .text_sm()
                                        .font_bold()
                                        .text_color(cx.theme().foreground)
                                        .child(lang.pick("Ders Bazlı Başarı", "Accuracy by Course")),
                                )
                                .when(accuracy_rows.is_empty(), |c| {
                                    c.child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(lang.pick("Henüz kayıt yok.", "No records yet.")),
                                    )
                                })
                                .children(accuracy_rows.into_iter().enumerate().map(
                                    |(idx, (name, c, t))| {
                                        let pct = if t > 0 {
                                            (c as f32 / t as f32) * 100.0
                                        } else {
                                            0.0
                                        };
                                        v_flex()
                                            .gap_1()
                                            .child(
                                                h_flex()
                                                    .justify_between()
                                                    .text_xs()
                                                    .child(
                                                        div()
                                                            .font_medium()
                                                            .text_color(cx.theme().foreground)
                                                            .child(name),
                                                    )
                                                    .child(
                                                        div()
                                                            .text_color(cx.theme().muted_foreground)
                                                            .child(format!("{c}/{t} ({pct:.0}%)")),
                                                    ),
                                            )
                                            .child(
                                                Progress::new(("course-acc", idx))
                                                    .small()
                                                    .value(pct)
                                                    .color(if pct >= 75.0 {
                                                        cx.theme().success
                                                    } else if pct >= 50.0 {
                                                        cx.theme().warning
                                                    } else {
                                                        cx.theme().danger
                                                    }),
                                            )
                                    },
                                )),
                        )
                        .child(
                            surface_card(cx)
                                .flex_1()
                                .min_w(px(300.))
                                .child(
                                    div()
                                        .text_sm()
                                        .font_bold()
                                        .text_color(cx.theme().foreground)
                                        .child(lang.pick(
                                            "En Zayıf Konular (Tek Tıkla Güçlendir)",
                                            "Weakest Topics (1-Click Drill)",
                                        )),
                                )
                                .when(weakest.is_empty(), |c| {
                                    c.child(
                                        div()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(lang.pick(
                                                "Zayıf konu henüz belirlenmedi.",
                                                "No weak topics identified yet.",
                                            )),
                                    )
                                })
                                .children(weakest.into_iter().enumerate().map(
                                    |(idx, (topic, c, t))| {
                                        let pct = if t > 0 {
                                            (c as f32 / t as f32) * 100.0
                                        } else {
                                            0.0
                                        };
                                        let t_quiz = topic.clone();
                                        let t_explain = topic.clone();
                                        subtle_card(cx).child(
                                            h_flex()
                                                .items_center()
                                                .justify_between()
                                                .gap_2()
                                                .child(
                                                    v_flex()
                                                        .flex_1()
                                                        .gap_0p5()
                                                        .min_w_0()
                                                        .overflow_hidden()
                                                        .child(
                                                            div()
                                                                .text_sm()
                                                                .font_medium()
                                                                .text_color(cx.theme().foreground)
                                                                .truncate()
                                                                .child(topic),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .text_color(
                                                                    cx.theme().muted_foreground,
                                                                )
                                                                .child(format!(
                                                                    "{c}/{t} ({pct:.0}%)"
                                                                )),
                                                        ),
                                                )
                                                .child(
                                                    h_flex()
                                                        .flex_shrink_0()
                                                        .gap_1p5()
                                                        .child(
                                                            Button::new(("weak-drill", idx))
                                                                .xsmall()
                                                                .primary()
                                                                .label(lang.pick("5 Soru", "Drill 5Q"))
                                                                .disabled(busy)
                                                                .on_click(cx.listener(
                                                                    move |this, _, _, cx| {
                                                                        let q = t_quiz.clone();
                                                                        this.run_app_action(
                                                                            move |app| {
                                                                                app.start_new_quiz(
                                                                                    &q, 5,
                                                                                )
                                                                            },
                                                                            cx,
                                                                        );
                                                                    },
                                                                )),
                                                        )
                                                        .child(
                                                            Button::new(("weak-explain", idx))
                                                                .xsmall()
                                                                .outline()
                                                                .label(lang.pick("Anlat", "Explain"))
                                                                .disabled(busy)
                                                                .on_click(cx.listener(
                                                                    move |this, _, _, cx| {
                                                                        let e = t_explain.clone();
                                                                        this.run_app_action(
                                                                            move |app| {
                                                                                app.start_explain_topic(&e)
                                                                            },
                                                                            cx,
                                                                        );
                                                                    },
                                                                )),
                                                        ),
                                                ),
                                        )
                                    },
                                )),
                        ),
                )
                // Recent Sessions
                .child(
                    surface_card(cx)
                        .child(
                            div()
                                .text_sm()
                                .font_bold()
                                .text_color(cx.theme().foreground)
                                .child(lang.pick("Son Oturumlar", "Recent Sessions")),
                        )
                        .when(recent_sessions.is_empty(), |c| {
                            c.child(
                                div()
                                    .text_xs()
                                    .text_color(cx.theme().muted_foreground)
                                    .child(lang.pick("Henüz tamamlanan oturum yok.", "No completed sessions yet.")),
                            )
                        })
                        .children(recent_sessions.into_iter().enumerate().map(
                            |(idx, (subj, topic, c, t, mins, ended))| {
                                h_flex()
                                    .id(("recent-session", idx))
                                    .items_center()
                                    .justify_between()
                                    .py_1p5()
                                    .px_2()
                                    .rounded(cx.theme().radius)
                                    .hover(|s| s.bg(cx.theme().accent.opacity(0.35)))
                                    .child(
                                        h_flex()
                                            .flex_1()
                                            .gap_2()
                                            .items_center()
                                            .min_w_0()
                                            .overflow_hidden()
                                            .child(soft_pill(subj, cx.theme().primary, cx))
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .text_sm()
                                                    .text_color(cx.theme().foreground)
                                                    .truncate()
                                                    .child(topic),
                                            ),
                                    )
                                    .child(
                                        h_flex()
                                            .flex_shrink_0()
                                            .gap_3()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(format!("{c}/{t}"))
                                            .child(format!("{mins:.1}m"))
                                            .child(ended),
                                    )
                            },
                        )),
                ),
        )
        .into_any_element()
}
