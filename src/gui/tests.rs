use super::workspace::{self, StudiaWorkspace};
use crate::ai::Question;
use crate::app::{ANKI_TAB, App as StudiaApp, DENEME_TAB, PLAN_TAB};
use crate::fsrs_engine::{BinaryRating, CardKind, CardStatus};
use crate::i18n::Lang;
use crate::store::NewFlashcard;
use chrono::Utc;
use gpui_kit::base::Root;
use gpui_kit::component::{ActiveTheme as _, WindowExt as _};
use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AppContext as _, Bounds, Point, TestAppContext, WindowBounds, WindowHandle, WindowOptions, px,
    size,
};
use std::fs;

fn open_test_workspace_sized(
    cx: &mut TestAppContext,
    app: StudiaApp,
    dark_mode: bool,
    width: f32,
    height: f32,
) -> (WindowHandle<Root>, gpui_kit::Entity<StudiaWorkspace>) {
    cx.update(|cx| {
        gpui_kit::init(cx);
        workspace::bind_global_keys(cx);
        super::theme::install(dark_mode, cx);
    });
    let app_cell = std::cell::RefCell::new(Some(app));
    cx.update(|cx| {
        let bounds = Bounds {
            origin: Point::default(),
            size: size(px(width), px(height)),
        };
        let (window, entity) = gpui_kit::open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            cx,
            |window, cx| {
                let opened = app_cell
                    .borrow_mut()
                    .take()
                    .expect("test builder runs once");
                cx.new(|cx| StudiaWorkspace::new(opened, dark_mode, window, cx))
            },
        )
        .expect("open gui test window");
        (window.downcast::<Root>().expect("Root"), entity)
    })
}

fn open_test_workspace(
    cx: &mut TestAppContext,
    app: StudiaApp,
    dark_mode: bool,
) -> (WindowHandle<Root>, gpui_kit::Entity<StudiaWorkspace>) {
    open_test_workspace_sized(cx, app, dark_mode, 1200., 800.)
}

#[gpui_kit::test]
fn gui_empty_workspace_onboarding_and_live_lang_theme_toggles(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    let app = StudiaApp::open_with(dir.path(), Lang::En).unwrap();
    let (handle, ws) = open_test_workspace(cx, app, true);

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(cx.theme().is_dark());
        let dark_bg = cx.theme().background;
        let en_placeholder = ws
            .read(cx)
            .ask_input
            .read(cx)
            .presentation()
            .placeholder()
            .clone();

        window.click("tb-lang-btn", cx);
        window.click("tb-theme-btn", cx);
        window.render_frame(cx);
        assert!(!cx.theme().is_dark());
        assert_ne!(cx.theme().background, dark_bg);

        let tr_placeholder = ws
            .read(cx)
            .ask_input
            .read(cx)
            .presentation()
            .placeholder()
            .clone();
        assert_ne!(tr_placeholder, en_placeholder);

        window.click("tb-zen-btn", cx);
        window.render_frame(cx);
        window.click("tb-zen-btn", cx);
        window.render_frame(cx);

        window.click("tb-coach-btn", cx);
        window.render_frame(cx);
        window.click("tb-coach-btn", cx);
        window.render_frame(cx);

        window.click("omni-command-trigger", cx);
        window.render_frame(cx);
        assert!(window.has_active_dialog(cx));
        window.close_dialog(cx);
        window.render_frame(cx);

        window.click("tb-help-btn", cx);
        window.render_frame(cx);
        assert!(window.has_active_sheet(cx));
        window.close_sheet(cx);
        window.render_frame(cx);
    })
    .unwrap();

    ws.read_with(cx, |ws, _| {
        assert_eq!(ws.app.lang, Lang::Tr);
        assert_eq!(ws.app.store.state("lang").unwrap().as_deref(), Some("tr"));
        assert_eq!(
            ws.app.store.state("gui_theme").unwrap().as_deref(),
            Some("light")
        );
    });
}

#[gpui_kit::test]
fn gui_min_size_light_and_dark_all_views_and_studios_render_cleanly(cx: &mut TestAppContext) {
    use crate::course::{CourseConfig, DayConfig, TaskConfig};

    let dir = tempfile::tempdir().unwrap();
    let yds_dir = dir.path().join("resources").join("yds");
    let toefl_dir = dir.path().join("resources").join("toefl");
    fs::create_dir_all(&yds_dir).unwrap();
    fs::create_dir_all(&toefl_dir).unwrap();
    fs::write(
        yds_dir.join("notes.md"),
        "# Grammar Notes\nConditionals and inversion.\n",
    )
    .unwrap();
    fs::write(
        toefl_dir.join("reading.md"),
        "# Academic Reading\nInference strategies.\n",
    )
    .unwrap();

    let days: Vec<DayConfig> = (1..=18)
        .map(|day| DayConfig {
            day,
            title: format!("Day {day}: Advanced Clauses, Conjunctions & Long Reading Practice"),
            tasks: vec![
                TaskConfig {
                    command: "/anlat".into(),
                    label: "Konu anlatımı ve özet notlar (uzun görev etiketi taşmamalı)".into(),
                },
                TaskConfig {
                    command: "/quiz".into(),
                    label: "10 soruluk zaman kipleri pekiştirme testi".into(),
                },
                TaskConfig {
                    command: "/ankiyap".into(),
                    label: "Yüksek getirili bağlaç kartları tekrarı".into(),
                },
            ],
        })
        .collect();
    let yds_cfg = CourseConfig {
        title: Some("YDS Master".into()),
        persona: None,
        exam: None,
        plan: days,
    };
    fs::write(
        yds_dir.join("course.json"),
        serde_json::to_string_pretty(&yds_cfg).unwrap(),
    )
    .unwrap();

    let toefl_cfg = CourseConfig {
        title: Some("TOEFL iBT".into()),
        persona: None,
        exam: None,
        plan: vec![DayConfig {
            day: 1,
            title: "Integrated Listening & Speaking".into(),
            tasks: vec![TaskConfig {
                command: "/sor".into(),
                label: "Read passage carefully".into(),
            }],
        }],
    };
    fs::write(
        toefl_dir.join("course.json"),
        serde_json::to_string_pretty(&toefl_cfg).unwrap(),
    )
    .unwrap();

    let mut app = StudiaApp::open_with(dir.path(), Lang::Tr).unwrap();
    app.store
        .add_questions(
            "yds",
            "Conjunctions & Inversion",
            vec![
                Question {
                    question: "Hardly ____ the announcement begun when the hall fell silent.".into(),
                    choices: vec![
                        "had".into(),
                        "has".into(),
                        "did".into(),
                        "was".into(),
                        "were".into(),
                    ],
                    answer_index: 0,
                    explanation: "Inversion after negative adverbial 'Hardly' requires 'had'.".into(),
                    source: "notes.md".into(),
                    topic: Some("Inversion".into()),
                },
                Question {
                    question: "Despite the heavy rain, the archaeological excavation continued as planned."
                        .into(),
                    choices: vec![
                        "Although".into(),
                        "Despite".into(),
                        "Whereas".into(),
                        "Unless".into(),
                        "Provided".into(),
                    ],
                    answer_index: 1,
                    explanation: "'Despite' takes a noun phrase.".into(),
                    source: "notes.md".into(),
                    topic: Some("Conjunctions".into()),
                },
            ],
        )
        .unwrap();
    app.store
        .add_flashcards(
            vec![
                NewFlashcard {
                    subject: "yds".into(),
                    tag: "#YDS::Baglaclar".into(),
                    status: CardStatus::Active,
                    card_type: CardKind::Qa,
                    context_prefix: "In contrast to".into(),
                    front: "Notwithstanding the obstacles, the team persevered.".into(),
                    back: "Engellere rağmen ekip azimle devam etti.".into(),
                    extra_context: "Preposition equivalent to 'in spite of'.".into(),
                    mnemonic_hint: Some("not-with-standing = rağmen".into()),
                    is_high_yield: true,
                    source_question_id: None,
                },
                NewFlashcard {
                    subject: "yds".into(),
                    tag: "#YDS::Fiiller".into(),
                    status: CardStatus::Active,
                    card_type: CardKind::Qa,
                    context_prefix: "Academic Verb".into(),
                    front: "corroborate".into(),
                    back: "doğrulamak, desteklemek".into(),
                    extra_context: "Used with evidence or findings.".into(),
                    mnemonic_hint: None,
                    is_high_yield: false,
                    source_question_id: None,
                },
            ],
            Utc::now(),
        )
        .unwrap();
    app.refresh().unwrap();
    let yds_idx = app.subjects.iter().position(|s| s.name == "yds").unwrap();
    app.select_subject_by_index(yds_idx).unwrap();
    app.plan_start().unwrap();
    for _ in 0..9 {
        app.plan_next_day();
    }

    let (handle, ws) = open_test_workspace_sized(cx, app, false, 920., 620.);

    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        assert!(!cx.theme().is_dark());

        for tab in 0..8 {
            ws.update(cx, |this, cx| {
                let _ = this.app.select_tab(tab);
                cx.notify();
            });
            window.render_frame(cx);
        }

        ws.update(cx, |this, cx| {
            this.app.start_sample_quiz().unwrap();
            cx.notify();
        });
        window.render_frame(cx);
        window.click(("quiz-choice", 1usize), cx);
        window.render_frame(cx);
        window.click("quiz-next-btn", cx);
        window.render_frame(cx);
        ws.update(cx, |this, cx| {
            let _ = this.app.end_session_early();
            cx.notify();
        });
        window.render_frame(cx);

        ws.update(cx, |this, cx| {
            let _ = this.app.select_tab(ANKI_TAB);
            this.app.start_anki_review().unwrap();
            cx.notify();
        });
        window.render_frame(cx);
        window.click("anki-reveal-btn", cx);
        window.render_frame(cx);
        window.click("anki-good-btn", cx);
        window.render_frame(cx);
        ws.update(cx, |this, cx| {
            this.app.close_anki_session();
            cx.notify();
        });
        window.render_frame(cx);

        ws.update(cx, |this, cx| {
            let _ = this.app.select_tab(PLAN_TAB);
            let _ = this.app.open_plan_studio_ai();
            cx.notify();
        });
        window.render_frame(cx);
        ws.update(cx, |this, cx| {
            let _ = this.app.cancel_pending();
            this.app.close_plan_studio();
            cx.notify();
        });
        window.render_frame(cx);

        ws.update(cx, |this, cx| {
            this.open_ai_settings_dialog(window, cx);
        });
        window.render_frame(cx);
        assert!(window.has_active_dialog(cx));
        window.close_dialog(cx);
        window.render_frame(cx);

        ws.update(cx, |this, cx| {
            this.open_plan_editor_dialog(window, cx);
        });
        window.render_frame(cx);
        assert!(window.has_active_dialog(cx));
        window.close_dialog(cx);
        window.render_frame(cx);

        window.click("tb-theme-btn", cx);
        window.render_frame(cx);
        assert!(cx.theme().is_dark());

        for tab in 0..8 {
            ws.update(cx, |this, cx| {
                let _ = this.app.select_tab(tab);
                cx.notify();
            });
            window.render_frame(cx);
        }
    })
    .unwrap();
}

#[gpui_kit::test]
fn gui_all_eight_views_render_and_course_switch_updates_plan(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir_all(dir.path().join("resources/Alpha")).unwrap();
    fs::create_dir_all(dir.path().join("resources/Beta")).unwrap();
    fs::write(dir.path().join("resources/Alpha/notes.md"), "Alpha notes").unwrap();
    fs::write(dir.path().join("resources/Beta/notes.md"), "Beta notes").unwrap();
    fs::write(
        dir.path().join("resources/Alpha/course.json"),
        r#"{"title":"Alpha","plan":[{"day":1,"title":"Day One","tasks":[{"command":"/quiz Intro 5","label":"Intro Quiz"}]}]}"#,
    )
    .unwrap();

    let mut app = StudiaApp::open_with(dir.path(), Lang::En).unwrap();
    app.tab = 4;
    let (handle, ws) = open_test_workspace(cx, app, true);

    cx.update_window(handle.into(), |_, window, cx| {
        for tab in [0, 1, 2, 3, 4, DENEME_TAB, PLAN_TAB, ANKI_TAB] {
            ws.update(cx, |this, cx| {
                this.run_app_action(move |app| app.select_tab(tab), cx);
            });
            window.render_frame(cx);
        }
        ws.update(cx, |this, cx| {
            this.run_app_action(|app| app.select_subject_by_index(1), cx);
        });
        window.render_frame(cx);
    })
    .unwrap();

    ws.read_with(cx, |ws, _| {
        assert_eq!(ws.app.subjects[ws.app.selected].name, "Beta");
        assert!(ws.app.course.plan.is_empty());
        assert_eq!(
            ws.app.store.state("active_subject").unwrap().as_deref(),
            Some("Beta")
        );
    });
}

#[gpui_kit::test]
fn gui_sample_quiz_answers_and_fsrs_card_review_work(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir_all(dir.path().join("resources/Calculus")).unwrap();
    fs::write(
        dir.path().join("resources/Calculus/notes.md"),
        "Derivatives",
    )
    .unwrap();

    let mut app = StudiaApp::open_with(dir.path(), Lang::En).unwrap();
    app.store
        .add_flashcards(
            vec![NewFlashcard {
                subject: "Calculus".into(),
                tag: "#Calculus::Derivatives".into(),
                status: CardStatus::Active,
                card_type: CardKind::Qa,
                context_prefix: String::new(),
                front: "d/dx(x^2)?".into(),
                back: "2x".into(),
                extra_context: String::new(),
                mnemonic_hint: None,
                is_high_yield: true,
                source_question_id: None,
            }],
            Utc::now(),
        )
        .unwrap();
    app.store
        .add_questions(
            "Calculus",
            "Limits",
            vec![Question {
                question: "lim x->0 sin(x)/x?".into(),
                choices: ["0", "1", "inf", "-1"].map(String::from).into(),
                answer_index: 1,
                explanation: "Standard trig limit = 1.".into(),
                source: "notes.md".into(),
                topic: Some("Limits".into()),
            }],
        )
        .unwrap();
    app.refresh().unwrap();

    let (handle, ws) = open_test_workspace(cx, app, true);

    cx.update_window(handle.into(), |_, window, cx| {
        ws.update(cx, |this, cx| {
            this.run_app_action(|app| app.start_sample_quiz(), cx);
        });
        window.render_frame(cx);
        window.click(("quiz-choice", 1usize), cx);
        window.render_frame(cx);
    })
    .unwrap();

    ws.read_with(cx, |ws, _| {
        assert!(ws.app.feedback.is_some());
        assert!(ws.app.session.is_some());
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.click("quiz-next-btn", cx);
        ws.update(cx, |this, cx| {
            this.run_app_action(
                |app| {
                    app.select_tab(ANKI_TAB)?;
                    app.start_anki_review()
                },
                cx,
            );
        });
        window.render_frame(cx);
        window.click("anki-reveal-btn", cx);
        window.render_frame(cx);
        window.click("anki-good-btn", cx);
        window.render_frame(cx);
    })
    .unwrap();

    ws.read_with(cx, |ws, _| {
        assert!(ws.app.anki_session.is_none());
        let summary = ws.app.anki_summary.as_ref().expect("summary shown");
        assert_eq!((summary.total, summary.good, summary.again), (1, 1, 0));
        assert_eq!(
            ws.app.anki_stats.due_learning + ws.app.anki_stats.due_reviews,
            0
        );
        let _ = BinaryRating::Good;
    });

    cx.update_window(handle.into(), |_, window, cx| {
        window.click("anki-summary-close-btn", cx);
        window.render_frame(cx);
    })
    .unwrap();

    ws.read_with(cx, |ws, _| {
        assert!(ws.app.anki_summary.is_none());
    });
}

#[gpui_kit::test]
fn gui_ai_settings_and_plan_editor_dialogs_open_and_close_cleanly(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir_all(dir.path().join("resources/Physics")).unwrap();
    fs::write(dir.path().join("resources/Physics/notes.md"), "Kinematics").unwrap();
    let app = StudiaApp::open_with(dir.path(), Lang::En).unwrap();
    let (handle, ws) = open_test_workspace(cx, app, true);

    cx.update_window(handle.into(), |_, window, cx| {
        ws.update(cx, |this, cx| {
            this.open_ai_settings_dialog(window, cx);
        });
        window.render_frame(cx);
        assert!(window.has_active_dialog(cx));
        window.close_dialog(cx);
        ws.update(cx, |this, _| this.app.close_modal());

        ws.update(cx, |this, cx| {
            this.open_plan_editor_dialog(window, cx);
        });
        window.render_frame(cx);
        assert!(window.has_active_dialog(cx));
        window.close_dialog(cx);
        ws.update(cx, |this, _| this.app.close_modal());

        ws.update(cx, |this, cx| {
            this.open_command_palette(window, cx);
        });
        window.render_frame(cx);
        assert!(window.has_active_dialog(cx));
        window.close_dialog(cx);
    })
    .unwrap();

    ws.read_with(cx, |ws, _| {
        assert!(ws.app.modal.is_none());
    });
}

#[gpui_kit::test]
fn gui_lesson_toggles_schematic_notes_view(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir_all(dir.path().join("resources/Termo")).unwrap();
    let mut app = StudiaApp::open_with(dir.path(), Lang::Tr).unwrap();
    app.lesson = Some("### Konu\n- madde".into());
    app.lesson_topic = "Termodinamik".into();
    app.lesson_notes = crate::notes::sanitize(crate::notes::sample());
    app.tab = 4;
    let (handle, ws) = open_test_workspace(cx, app, true);
    cx.update_window(handle.into(), |_, window, cx| {
        window.render_frame(cx);
        window.click("lesson-notes-btn", cx);
        window.render_frame(cx);
        assert!(ws.read(cx).app.lesson_show_notes);
        window.click("tb-theme-btn", cx);
        window.render_frame(cx);
        window.click("lesson-notes-btn", cx);
        window.render_frame(cx);
        assert!(!ws.read(cx).app.lesson_show_notes);
    })
    .unwrap();
}

#[gpui_kit::test]
fn gui_renders_cloze_flashcards_and_latex_math_in_lessons_and_quiz(cx: &mut TestAppContext) {
    let dir = tempfile::tempdir().unwrap();
    fs::create_dir_all(dir.path().join("resources/Termo")).unwrap();
    fs::write(
        dir.path().join("resources/Termo/notes.md"),
        "Termodinamik notları",
    )
    .unwrap();

    let mut app = StudiaApp::open_with(dir.path(), Lang::Tr).unwrap();
    app.store
        .add_flashcards(
            vec![
                NewFlashcard {
                    subject: "Termo".into(),
                    tag: "#YDS::Connectors".into(),
                    status: CardStatus::Active,
                    card_type: CardKind::Cloze,
                    context_prefix: "[YDS - Connectors]".into(),
                    front: "{{c1::Although}} introduces a finite clause expressing concession—acknowledging an opposing fact while the main claim holds.".into(),
                    back: "**Although (concession + finite clause)**".into(),
                    extra_context: "Example: Although the diagnostic tool is expensive, several clinics have adopted it.".into(),
                    mnemonic_hint: Some("Although + Subject + Verb; Despite + Noun Phrase".into()),
                    is_high_yield: true,
                    source_question_id: None,
                },
                NewFlashcard {
                    subject: "Termo".into(),
                    tag: "#Termo::Fazlar".into(),
                    status: CardStatus::Incubation,
                    card_type: CardKind::Cloze,
                    context_prefix: "[Termodinamik - Kritik Nokta]".into(),
                    front: "Kritik noktada buharlaşma gizli entalpisi {{c1::$h_{fg} = 0$::gizli ısı}} olur.".into(),
                    back: "$v_f = v_g = 0.003106\\text{ m}^3/\\text{kg}$ ve $h_{fg} = 0$".into(),
                    extra_context: "Kritik nokta: $373.95^\\circ\\text{C}$, $22\\,064\\text{ kPa}$.".into(),
                    mnemonic_hint: None,
                    is_high_yield: true,
                    source_question_id: None,
                },
            ],
            Utc::now(),
        )
        .unwrap();
    app.store
        .add_questions(
            "Termo",
            "Termodinamik Fazlar",
            vec![Question {
                question: "$500\\text{ kPa}$ basınçta kuruluk derecesi $x = 0.4$ olan karışımın entalpisi nedir?".into(),
                choices: vec![
                    "$h = 640.09\\text{ kJ/kg}$".into(),
                    "$h = 1483.29\\text{ kJ/kg}$".into(),
                    "$h_{fg} = 0$".into(),
                    "$v_f = v_g$".into(),
                    "$T > T_{doy}$".into(),
                ],
                answer_index: 1,
                explanation: "$h = h_f + x \\cdot h_{fg} = 640.09 + 0.4 \\times 2108.0 = 1483.29\\text{ kJ/kg}$.".into(),
                source: "notes.md".into(),
                topic: Some("Fazlar".into()),
            }],
        )
        .unwrap();
    app.refresh().unwrap();

    // Load a realistic Thermodynamics lesson containing inline + display LaTeX formulas.
    app.lesson = Some(
        "### Temel Kavramlar\n\
         - **Yeğin özellikler:** *(sıcaklık $T$, basınç $P$, yoğunluk $\\rho$, özgül hacim $v$, özgül entalpi $h$)*.\n\
         - Kritik noktada $v_f = v_g$ ve $h_{fg} = 0$ olur ($0 \\le x \\le 1$).\n\
         - Kuruluk derecesi: $x = m_{buhar} / m_{toplam}$ ve $R_u = 8.31447\\text{ kJ/kmol}\\cdot\\text{K}$.\n\
         - $500\\text{ kPa}$ ve $180^\\circ\\text{C}$'de $T > T_{doy}$, $v \\approx v_f$, $22\\,064\\text{ kPa}$, $0.003106\\text{ m}^3/\\text{kg}$.\n\n\
         $$\n\\frac{\\dot{Q}}{\\dot{m}} = h_2 - h_1 + \\sqrt{v^2}\n$$\n"
            .into(),
    );
    app.lesson_topic = "Termodinamik Sistemler".into();
    app.tab = 4;

    let (handle, ws) = open_test_workspace(cx, app, true);

    cx.update_window(handle.into(), |_, window, cx| {
        // 1. Render Thermodynamics lesson with inline + display LaTeX (dark & light)
        window.render_frame(cx);
        let lesson_rendered = ws.read(cx).lesson_md.rendered_text(cx);
        assert!(
            lesson_rendered.contains('ρ')
                && lesson_rendered.contains('≤')
                && lesson_rendered.contains("180°C"),
            "expected rendered LaTeX math symbols in lesson, got: {lesson_rendered}"
        );
        assert!(
            !lesson_rendered.contains("\\rho")
                && !lesson_rendered.contains("\\le")
                && !lesson_rendered.contains("\\text{")
                && !lesson_rendered.contains("$T$"),
            "raw LaTeX syntax leaked into rendered lesson: {lesson_rendered}"
        );
        window.click("tb-theme-btn", cx);
        window.render_frame(cx);
        window.click("tb-theme-btn", cx);
        window.render_frame(cx);

        // Close lesson and verify Quiz choices & feedback with LaTeX formulas
        ws.update(cx, |this, cx| {
            let _ = this.app.close_lesson();
            this.app.start_saved_quiz().unwrap();
            cx.notify();
        });
        window.render_frame(cx);
        window.click(("quiz-choice", 1usize), cx);
        window.render_frame(cx);
        let feedback_rendered = ws.read(cx).quiz_feedback_md.rendered_text(cx);
        assert!(
            feedback_rendered.contains('×') && !feedback_rendered.contains("\\times"),
            "expected rendered math in quiz feedback, got: {feedback_rendered}"
        );
        ws.update(cx, |this, cx| {
            let _ = this.app.end_session_early();
            cx.notify();
        });
        window.render_frame(cx);

        // 2. Render Cloze flashcard unrevealed -> revealed (dark & light)
        ws.update(cx, |this, cx| {
            let _ = this.app.select_tab(ANKI_TAB);
            this.app.start_anki_review().unwrap();
            cx.notify();
        });
        window.render_frame(cx);
        let unrevealed_front = ws.read(cx).card_front_md.rendered_text(cx);
        assert!(
            unrevealed_front.contains("[ ··· ]")
                && !unrevealed_front.contains("{{c1::")
                && !unrevealed_front.contains("Although"),
            "unrevealed cloze front should mask answer cleanly, got: {unrevealed_front}"
        );
        window.click("anki-reveal-btn", cx);
        window.render_frame(cx);
        let revealed_front = ws.read(cx).card_front_md.rendered_text(cx);
        assert!(
            revealed_front.contains("Although") && !revealed_front.contains("{{c1::"),
            "revealed cloze front should fill answer cleanly, got: {revealed_front}"
        );
        window.click("tb-theme-btn", cx);
        window.render_frame(cx);

        // 3. Close review and inspect Incubation view with math cloze card
        ws.update(cx, |this, cx| {
            this.app.close_anki_session();
            this.app.set_anki_view(crate::app::AnkiView::Incubation);
            cx.notify();
        });
        window.render_frame(cx);
        let inc_front = ws.read(cx).inc_front_md.rendered_text(cx);
        assert!(
            !inc_front.contains("{{c1::"),
            "incubation front should not show raw cloze braces, got: {inc_front}"
        );

        // 4. Browser view lists every card and renders the selected one.
        ws.update(cx, |this, cx| {
            this.app.set_anki_view(crate::app::AnkiView::Browse);
            cx.notify();
        });
        window.render_frame(cx);
        assert!(!ws.read(cx).app.anki_browse.is_empty());
        let browse_front = ws.read(cx).inc_front_md.rendered_text(cx);
        assert!(
            !browse_front.contains("{{c1::"),
            "browser preview should not show raw cloze braces, got: {browse_front}"
        );
    })
    .unwrap();
}
