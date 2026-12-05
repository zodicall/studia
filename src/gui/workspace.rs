use super::{
    markdown::CachedMarkdown,
    modals::{ai_settings, palette, plan_editor},
    pomodoro::FocusTimer,
    views,
};
use crate::app::{ANKI_TAB, App as StudiaApp, CoachMode, DENEME_TAB, PLAN_TAB};
use crate::config;
use crate::fsrs_engine::BinaryRating;
use crate::i18n::Lang;
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, IconName, Sizable as _, StyledExt as _, TitleBar,
    WindowExt as _,
    animation::{EffectTransition, ease_out_cubic},
    button::{Button, ButtonVariants as _},
    h_flex,
    input::{InputEvent, InputState},
    notification::{Notification, NotificationType},
    progress::ProgressCircle,
    shimmer::ShimmerText,
    sidebar::{
        Sidebar, SidebarCollapsible, SidebarFooter, SidebarGroup, SidebarHeader, SidebarMenu,
        SidebarMenuItem, SidebarToggleButton,
    },
    status_bar::StatusBar,
    v_flex,
};
use gpui_kit::{
    App, AppContext as _, Context, Div, Entity, FocusHandle, Focusable, InteractiveElement as _,
    IntoElement, KeyBinding, KeyDownEvent, MouseButton, ParentElement as _, Render, SharedString,
    Stateful, StatefulInteractiveElement as _, Styled as _, Subscription, Task,
    TestSupportExt as _, Window, div, prelude::FluentBuilder as _, px,
};
use std::time::{Duration, Instant};

gpui_kit::actions!(
    studia,
    [
        OpenPalette,
        OpenSettings,
        OpenHelp,
        ToggleTheme,
        ToggleLang,
        ToggleCoach,
        ToggleListener,
        ToggleZen,
        IndexSources,
        Tab1,
        Tab2,
        Tab3,
        Tab4,
        Tab5,
        Tab6,
        Tab7,
        Tab8
    ]
);

pub fn bind_global_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("ctrl-k", OpenPalette, None),
        KeyBinding::new("cmd-k", OpenPalette, None),
        KeyBinding::new("f1", OpenHelp, None),
        KeyBinding::new("f2", ToggleListener, None),
        KeyBinding::new("f3", ToggleCoach, None),
        KeyBinding::new("f4", ToggleLang, None),
        KeyBinding::new("f5", OpenSettings, None),
        KeyBinding::new("f6", ToggleTheme, None),
        KeyBinding::new("f11", ToggleZen, None),
        KeyBinding::new("ctrl-1", Tab1, None),
        KeyBinding::new("cmd-1", Tab1, None),
        KeyBinding::new("ctrl-2", Tab2, None),
        KeyBinding::new("cmd-2", Tab2, None),
        KeyBinding::new("ctrl-3", Tab3, None),
        KeyBinding::new("cmd-3", Tab3, None),
        KeyBinding::new("ctrl-4", Tab4, None),
        KeyBinding::new("cmd-4", Tab4, None),
        KeyBinding::new("ctrl-5", Tab5, None),
        KeyBinding::new("cmd-5", Tab5, None),
        KeyBinding::new("ctrl-6", Tab6, None),
        KeyBinding::new("cmd-6", Tab6, None),
        KeyBinding::new("ctrl-7", Tab7, None),
        KeyBinding::new("cmd-7", Tab7, None),
        KeyBinding::new("ctrl-8", Tab8, None),
        KeyBinding::new("cmd-8", Tab8, None),
    ]);
}

pub struct StudiaWorkspace {
    pub app: StudiaApp,
    pub dark_mode: bool,
    pub sidebar_collapsed: bool,
    pub zen_mode: bool,
    pub pomodoro: FocusTimer,
    pub focus_handle: FocusHandle,
    pub last_asked_prompt: Option<String>,
    last_toast_status: String,

    pub ask_input: Entity<InputState>,
    pub quiz_topic_input: Entity<InputState>,
    pub quiz_count_input: Entity<InputState>,
    pub lesson_chat_input: Entity<InputState>,
    pub deneme_chat_input: Entity<InputState>,
    pub plan_chat_input: Entity<InputState>,
    pub anki_topic_input: Entity<InputState>,
    pub anki_count_input: Entity<InputState>,
    pub anki_browse_input: Entity<InputState>,

    pub ask_md: CachedMarkdown,
    pub quiz_question_md: CachedMarkdown,
    pub quiz_feedback_md: CachedMarkdown,
    pub quiz_summary_md: CachedMarkdown,
    pub lesson_md: CachedMarkdown,
    pub card_front_md: CachedMarkdown,
    pub card_back_md: CachedMarkdown,
    pub card_extra_md: CachedMarkdown,
    pub card_mnemonic_md: CachedMarkdown,
    pub inc_front_md: CachedMarkdown,
    pub inc_back_md: CachedMarkdown,

    _subscriptions: Vec<Subscription>,
    _poll_task: Task<()>,
}

impl Focusable for StudiaWorkspace {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl StudiaWorkspace {
    pub fn new(
        app: StudiaApp,
        dark_mode: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let lang = app.lang;
        let focus_handle = cx.focus_handle();
        focus_handle.focus(window, cx);

        let ask_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(lang.pick(
                "Notlarına soru sor veya /komut yaz…",
                "Ask a question from your notes or run a /command…",
            ))
        });
        let quiz_topic_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(lang.pick(
                "Konu (örn. Bağlaçlar / Genel)",
                "Topic (e.g. Integrals / General)",
            ))
        });
        let quiz_count_input = cx.new(|cx| InputState::new(window, cx).default_value("10"));
        let lesson_chat_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(lang.pick(
                "Ders hakkında takip sorusu sor…",
                "Ask a follow-up question about this lesson…",
            ))
        });
        let deneme_chat_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(lang.pick(
                "Koça sor veya soru numarası yaz…",
                "Ask coach or enter question number…",
            ))
        });
        let plan_chat_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(lang.pick(
                "Hedeflerini, günlük süreni ve odak konularını yaz…",
                "Describe your exam date, daily pace, and weak topics…",
            ))
        });
        let anki_topic_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(lang.pick(
                "Kart konusu (örn. Bağlaçlar)",
                "Card topic (e.g. Organic Chemistry)",
            ))
        });
        let anki_count_input = cx.new(|cx| InputState::new(window, cx).default_value("15"));
        let anki_browse_input = cx.new(|cx| {
            InputState::new(window, cx).placeholder(lang.pick(
                "Kartlarda ara (ön yüz, arka yüz, etiket)…",
                "Search cards (front, back, tag)…",
            ))
        });

        let mut subs = Vec::new();
        subs.push(cx.subscribe_in(
            &ask_input,
            window,
            |this, _, ev: &InputEvent, window, cx| {
                if matches!(ev, InputEvent::PressEnter { .. }) {
                    this.submit_ask_input(window, cx);
                }
            },
        ));
        subs.push(cx.subscribe_in(
            &quiz_topic_input,
            window,
            |this, _, ev: &InputEvent, window, cx| {
                if matches!(ev, InputEvent::PressEnter { .. }) {
                    this.submit_new_quiz(window, cx);
                }
            },
        ));
        subs.push(cx.subscribe_in(
            &quiz_count_input,
            window,
            |this, _, ev: &InputEvent, window, cx| {
                if matches!(ev, InputEvent::PressEnter { .. }) {
                    this.submit_new_quiz(window, cx);
                }
            },
        ));
        subs.push(cx.subscribe_in(
            &lesson_chat_input,
            window,
            |this, _, ev: &InputEvent, window, cx| {
                if matches!(ev, InputEvent::PressEnter { .. }) {
                    this.submit_lesson_chat(window, cx);
                }
            },
        ));
        subs.push(cx.subscribe_in(
            &deneme_chat_input,
            window,
            |this, _, ev: &InputEvent, window, cx| {
                if matches!(ev, InputEvent::PressEnter { .. }) {
                    this.submit_deneme_chat(window, cx);
                }
            },
        ));
        subs.push(cx.subscribe_in(
            &plan_chat_input,
            window,
            |this, _, ev: &InputEvent, window, cx| {
                if matches!(ev, InputEvent::PressEnter { .. }) {
                    this.submit_plan_chat(window, cx);
                }
            },
        ));
        subs.push(cx.subscribe_in(
            &anki_topic_input,
            window,
            |this, _, ev: &InputEvent, window, cx| {
                if matches!(ev, InputEvent::PressEnter { .. }) {
                    this.submit_generate_flashcards(window, cx);
                }
            },
        ));

        subs.push(cx.subscribe_in(
            &anki_browse_input,
            window,
            |_, _, ev: &InputEvent, _, cx| {
                if matches!(ev, InputEvent::Change) {
                    cx.notify();
                }
            },
        ));

        let ask_md = CachedMarkdown::new("", cx);
        let quiz_question_md = CachedMarkdown::new("", cx);
        let quiz_feedback_md = CachedMarkdown::new("", cx);
        let quiz_summary_md = CachedMarkdown::new("", cx);
        let lesson_md = CachedMarkdown::new("", cx);
        let card_front_md = CachedMarkdown::new("", cx);
        let card_back_md = CachedMarkdown::new("", cx);
        let card_extra_md = CachedMarkdown::new("", cx);
        let card_mnemonic_md = CachedMarkdown::new("", cx);
        let inc_front_md = CachedMarkdown::new("", cx);
        let inc_back_md = CachedMarkdown::new("", cx);

        let window_handle = window.window_handle();
        let poll_task = cx.spawn(async move |weak, cx| {
            let mut last_refresh = Instant::now();
            let mut last_pomodoro = Instant::now();
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(100))
                    .await;
                let mut should_stop = false;
                let _ = cx.update_window(window_handle, |_, window, cx| {
                    let ok = weak.update(cx, |this, cx| {
                        this.poll_step(&mut last_refresh, &mut last_pomodoro, window, cx);
                    });
                    if ok.is_err() {
                        should_stop = true;
                    }
                });
                if should_stop {
                    break;
                }
            }
        });

        Self {
            app,
            dark_mode,
            sidebar_collapsed: false,
            zen_mode: false,
            pomodoro: FocusTimer::default(),
            focus_handle,
            last_asked_prompt: None,
            last_toast_status: String::new(),
            ask_input,
            quiz_topic_input,
            quiz_count_input,
            lesson_chat_input,
            deneme_chat_input,
            plan_chat_input,
            anki_topic_input,
            anki_count_input,
            anki_browse_input,
            ask_md,
            quiz_question_md,
            quiz_feedback_md,
            quiz_summary_md,
            lesson_md,
            card_front_md,
            card_back_md,
            card_extra_md,
            card_mnemonic_md,
            inc_front_md,
            inc_back_md,
            _subscriptions: subs,
            _poll_task: poll_task,
        }
    }

    fn poll_step(
        &mut self,
        last_refresh: &mut Instant,
        last_pomodoro: &mut Instant,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let prev_busy = self.app.is_busy();
        let prev_status = self.app.status.clone();
        let prev_tab = self.app.tab;
        let prev_answer = self.app.answer.len();
        let prev_models_loading = matches!(
            self.app.modal.as_ref(),
            Some(crate::modals::Modal::AiSettings(m)) if m.models_loading
        );

        if let Err(err) = self.app.poll() {
            let safe = config::redact_error(self.app.root(), &err);
            self.app.status = format!(
                "{}: {safe}",
                self.app.lang.pick("İşlem yapılamadı", "Action failed")
            );
        }

        let mut tick_redraw = false;
        let refresh_interval = if self.app.listener || self.app.is_busy() {
            Duration::from_secs(1)
        } else {
            Duration::from_secs(5)
        };
        if last_refresh.elapsed() >= refresh_interval {
            if let Err(err) = self.app.refresh() {
                self.app.status = format!(
                    "{}: {}",
                    self.app.lang.pick("Yenileme hatası", "Refresh failed"),
                    config::redact_error(self.app.root(), &err)
                );
            }
            *last_refresh = Instant::now();
            if self.app.is_busy() || self.app.anki_session.is_some() {
                tick_redraw = true;
            }
        }

        if last_pomodoro.elapsed() >= Duration::from_secs(1) {
            *last_pomodoro = Instant::now();
            let running = self.pomodoro.running;
            if let Some(finished) = self.pomodoro.tick_one_sec() {
                let msg = match finished {
                    super::pomodoro::SprintPhase::Focus => self.app.lang.pick(
                        "Odak sprinti tamamlandı! Kısa bir mola zamanı.",
                        "Focus sprint complete! Time for a short break.",
                    ),
                    super::pomodoro::SprintPhase::Break => self.app.lang.pick(
                        "Mola bitti! Yeni odak sprintine hazırsın.",
                        "Break finished! Ready for the next focus sprint.",
                    ),
                };
                window.push_notification(
                    Notification::new()
                        .message(msg)
                        .with_type(NotificationType::Success)
                        .autohide(true),
                    cx,
                );
                tick_redraw = true;
            } else if running {
                tick_redraw = true;
            }
        }

        self.app.tick();
        if let Err(err) = self.app.coach_tick() {
            self.app.status = format!(
                "{}: {}",
                self.app.lang.pick("Koç", "Coach"),
                config::redact_error(self.app.root(), &err)
            );
        }

        self.maybe_toast_status(window, cx);

        let now_models_loading = matches!(
            self.app.modal.as_ref(),
            Some(crate::modals::Modal::AiSettings(m)) if m.models_loading
        );
        if prev_busy != self.app.is_busy()
            || prev_status != self.app.status
            || prev_tab != self.app.tab
            || prev_answer != self.app.answer.len()
            || prev_models_loading != now_models_loading
            || tick_redraw
        {
            cx.notify();
        }
    }

    fn maybe_toast_status(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let status = self.app.status.trim();
        if status.is_empty() {
            self.last_toast_status.clear();
            return;
        }
        if status == self.last_toast_status {
            return;
        }
        if status.starts_with('✓') || status.starts_with('⚠') || status.starts_with("✨") {
            let kind = if status.starts_with('⚠') {
                NotificationType::Warning
            } else {
                NotificationType::Success
            };
            self.last_toast_status = status.to_string();
            window.push_notification(
                Notification::new()
                    .message(status.to_string())
                    .with_type(kind)
                    .autohide(true),
                cx,
            );
        }
    }

    pub fn run_app_action(
        &mut self,
        f: impl FnOnce(&mut StudiaApp) -> crate::Result<()>,
        cx: &mut Context<Self>,
    ) {
        self.app.clear_status();
        if let Err(err) = f(&mut self.app) {
            self.app.status = format!(
                "{}: {}",
                self.app.lang.pick("İşlem yapılamadı", "Action failed"),
                config::redact_error(self.app.root(), &err)
            );
        }
        cx.notify();
    }

    pub fn toggle_theme(&mut self, cx: &mut Context<Self>) {
        self.dark_mode = !self.dark_mode;
        super::theme::set_mode(self.dark_mode, cx);
        let _ = self
            .app
            .store
            .set_state("gui_theme", if self.dark_mode { "dark" } else { "light" });
        cx.notify();
    }

    pub fn sync_input_placeholders(&self, window: &mut Window, cx: &mut Context<Self>) {
        let lang = self.app.lang;
        self.ask_input.update(cx, |s, cx| {
            s.set_placeholder(
                lang.pick(
                    "Notlarına soru sor veya /komut yaz…",
                    "Ask a question from your notes or run a /command…",
                ),
                window,
                cx,
            );
        });
        self.quiz_topic_input.update(cx, |s, cx| {
            s.set_placeholder(
                lang.pick(
                    "Konu (örn. Bağlaçlar / Genel)",
                    "Topic (e.g. Integrals / General)",
                ),
                window,
                cx,
            );
        });
        self.lesson_chat_input.update(cx, |s, cx| {
            s.set_placeholder(
                lang.pick(
                    "Ders hakkında takip sorusu sor…",
                    "Ask a follow-up question about this lesson…",
                ),
                window,
                cx,
            );
        });
        self.deneme_chat_input.update(cx, |s, cx| {
            s.set_placeholder(
                lang.pick(
                    "Koça sor veya soru numarası yaz…",
                    "Ask coach or enter question number…",
                ),
                window,
                cx,
            );
        });
        self.plan_chat_input.update(cx, |s, cx| {
            s.set_placeholder(
                lang.pick(
                    "Hedeflerini, günlük süreni ve odak konularını yaz…",
                    "Describe your exam date, daily pace, and weak topics…",
                ),
                window,
                cx,
            );
        });
        self.anki_topic_input.update(cx, |s, cx| {
            s.set_placeholder(
                lang.pick(
                    "Kart konusu (örn. Bağlaçlar)",
                    "Card topic (e.g. Organic Chemistry)",
                ),
                window,
                cx,
            );
        });
    }

    pub fn toggle_lang_live(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.run_app_action(|app| app.toggle_lang(), cx);
        self.sync_input_placeholders(window, cx);
    }

    pub fn open_ai_settings_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.run_app_action(|app| app.open_ai_settings_modal(), cx);
        if let Some(crate::modals::Modal::AiSettings(modal)) = self.app.modal.as_ref() {
            let snapshot = (**modal).clone();
            let weak = cx.entity().downgrade();
            ai_settings::open_with(weak, self.app.lang, snapshot, window, cx);
        }
    }

    pub fn open_plan_editor_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.run_app_action(|app| app.open_plan_edit_modal(), cx);
        if let Some(crate::modals::Modal::PlanEdit(modal)) = self.app.modal.as_ref() {
            let snapshot = modal.clone();
            let weak = cx.entity().downgrade();
            plan_editor::open_with(weak, self.app.lang, snapshot, window, cx);
        }
    }

    pub fn open_command_palette(&self, window: &mut Window, cx: &mut Context<Self>) {
        let spec = palette::build_palette_spec(self);
        let weak = cx.entity().downgrade();
        palette::open_command_palette_with(weak, self.app.lang, spec, window, cx);
    }

    pub fn submit_ask_input(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.ask_input.read(cx).value().trim().to_string();
        if text.is_empty() {
            return;
        }
        self.ask_input
            .update(cx, |s, cx| s.set_value("", window, cx));
        if !text.starts_with('/') {
            self.last_asked_prompt = Some(text.clone());
        }
        self.run_app_action(|app| app.run_slash_or_ask(&text), cx);
    }

    pub fn submit_new_quiz(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let topic = self.quiz_topic_input.read(cx).value().trim().to_string();
        let count_raw = self.quiz_count_input.read(cx).value().trim().to_string();
        let count = if count_raw.is_empty() {
            10
        } else {
            count_raw.parse::<usize>().unwrap_or(0)
        };
        let _ = window;
        self.run_app_action(|app| app.start_new_quiz(&topic, count), cx);
    }

    pub fn submit_lesson_chat(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.lesson_chat_input.read(cx).value().trim().to_string();
        if text.is_empty() {
            return;
        }
        self.lesson_chat_input
            .update(cx, |s, cx| s.set_value("", window, cx));
        self.run_app_action(|app| app.send_lesson_followup(&text), cx);
    }

    pub fn submit_deneme_chat(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.deneme_chat_input.read(cx).value().trim().to_string();
        if text.is_empty() {
            return;
        }
        self.deneme_chat_input
            .update(cx, |s, cx| s.set_value("", window, cx));
        self.run_app_action(|app| app.send_deneme_chat_message(&text), cx);
    }

    pub fn submit_plan_chat(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.plan_chat_input.read(cx).value().trim().to_string();
        if text.is_empty() {
            return;
        }
        self.plan_chat_input
            .update(cx, |s, cx| s.set_value("", window, cx));
        self.run_app_action(|app| app.send_plan_chat_message(&text), cx);
    }

    pub fn submit_generate_flashcards(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let topic = self.anki_topic_input.read(cx).value().trim().to_string();
        if topic.is_empty() {
            return;
        }
        let count_raw = self.anki_count_input.read(cx).value().trim().to_string();
        let combined = if count_raw.is_empty() {
            topic
        } else {
            format!("{topic} {count_raw}")
        };
        self.anki_topic_input
            .update(cx, |s, cx| s.set_value("", window, cx));
        self.run_app_action(|app| app.generate_flashcards_from_input(&combined), cx);
    }

    fn handle_window_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if window.focused_input(cx).is_some()
            || window.has_active_dialog(cx)
            || window.has_active_sheet(cx)
        {
            return;
        }
        let ks = &event.keystroke;
        if ks.modifiers.control || ks.modifiers.platform || ks.modifiers.alt {
            return;
        }
        let key = ks.key.as_str();

        if key == "escape" {
            if self.zen_mode {
                self.zen_mode = false;
                cx.notify();
                return;
            }
            if self.app.is_busy() {
                self.run_app_action(|app| app.cancel_pending(), cx);
                return;
            }
            if self.app.anki_session.is_some() {
                self.app.close_anki_session();
                cx.notify();
                return;
            }
            if self.app.anki_summary.is_some() {
                self.app.close_anki_summary();
                cx.notify();
                return;
            }
            if self.app.session.is_some() && self.app.tab == self.app.session_tab {
                self.run_app_action(|app| app.end_session_early(), cx);
                return;
            }
        }

        // FSRS Card Session shortcuts
        if self.app.tab == ANKI_TAB
            && let Some(session) = self.app.anki_session.as_ref()
        {
            if key == "z" && !session.history.is_empty() {
                self.run_app_action(|app| app.undo_anki_rating(), cx);
                return;
            }
            if !session.revealed && (key == "space" || key == "enter") {
                self.app.reveal_anki_card();
                cx.notify();
                return;
            }
            if session.revealed {
                match key {
                    "1" => {
                        self.run_app_action(|app| app.rate_anki_card(BinaryRating::Again), cx);
                        return;
                    }
                    "2" => {
                        self.run_app_action(|app| app.rate_anki_card(BinaryRating::Good), cx);
                        return;
                    }
                    "r" if session.current().is_some_and(|c| c.is_leech) => {
                        self.run_app_action(|app| app.repair_current_leech(), cx);
                        return;
                    }
                    _ => {}
                }
            }
        }

        // Active Quiz/Review/Exam shortcuts
        if self.app.session.is_some()
            && self.app.tab == self.app.session_tab
            && self.app.lesson.is_none()
        {
            if self.app.feedback.is_none() {
                let choice = match key {
                    "a" | "1" => Some(0),
                    "b" | "2" => Some(1),
                    "c" | "3" => Some(2),
                    "d" | "4" => Some(3),
                    "e" | "5" => Some(4),
                    _ => None,
                };
                if let Some(c) = choice {
                    self.run_app_action(move |app| app.answer_current_question(c), cx);
                }
            } else {
                match key {
                    "enter" => self.run_app_action(|app| app.advance_quiz(), cx),
                    "t" if self.app.feedback_translation.is_some() => {
                        self.run_app_action(|app| app.toggle_translate_feedback(), cx);
                    }
                    "c" if self.app.last_wrong_choice.is_some() => {
                        self.run_app_action(|app| app.trigger_cuotiben_quiz(), cx);
                    }
                    _ => {}
                }
            }
        }
    }

    fn render_sidebar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let lang = self.app.lang;
        let collapsed = self.sidebar_collapsed;
        let active_tab = self.app.tab;
        let selected_subj = self.app.selected;
        let busy = self.app.is_busy();

        let due_quiz_total: i64 = self.app.subjects.get(selected_subj).map_or(0, |s| s.due);
        let due_fsrs_total = self.app.anki_stats.due_learning + self.app.anki_stats.due_reviews;

        let active_course_name = self
            .app
            .subjects
            .get(selected_subj)
            .map(|s| s.name.clone())
            .unwrap_or_else(|| lang.pick("Ders yok", "No course").into());

        let courses_menu =
            SidebarMenu::new()
                .gap_0p5()
                .children(self.app.subjects.iter().enumerate().map(|(idx, subj)| {
                    let active = idx == selected_subj;
                    let due = subj.due;
                    SidebarMenuItem::new(subj.name.clone())
                        .icon(Icon::new(if active {
                            LucideIcon::FolderOpen
                        } else {
                            LucideIcon::Folder
                        }))
                        .active(active)
                        .when(due > 0, |item| {
                            item.suffix(move |_, cx| {
                                views::soft_pill(format!("{due}"), cx.theme().warning, cx)
                            })
                        })
                        .on_click(cx.listener(move |this, _, _, cx| {
                            this.run_app_action(move |app| app.select_subject_by_index(idx), cx);
                        }))
                }));

        let study_flow_items = [
            (
                4usize,
                lang.pick("Bugün Kokpiti", "Today Cockpit"),
                LucideIcon::Calendar,
                0usize,
            ),
            (0, lang.pick("AI Eğitmen", "AI Tutor"), LucideIcon::Brain, 0),
            (
                1,
                lang.pick("Quiz Arenası", "Quiz Arena"),
                LucideIcon::Zap,
                0,
            ),
            (
                2,
                lang.pick("Tekrar", "Due Review"),
                LucideIcon::RotateCcw,
                due_quiz_total as usize,
            ),
            (
                ANKI_TAB,
                lang.pick("FSRS Kartlar", "FSRS Cards"),
                LucideIcon::Layers,
                due_fsrs_total,
            ),
        ];

        let strategy_items = [
            (
                DENEME_TAB,
                lang.pick("Denemeler & Koç", "Mock Exams"),
                LucideIcon::Trophy,
            ),
            (
                PLAN_TAB,
                lang.pick("Plan Stüdyosu", "Plan Studio"),
                LucideIcon::Sparkles,
            ),
            (3, lang.pick("Analitik", "Analytics"), LucideIcon::ChartPie),
        ];

        let study_menu = SidebarMenu::new()
            .gap_0p5()
            .children(
                study_flow_items
                    .into_iter()
                    .map(|(tab, label, icon, badge)| {
                        SidebarMenuItem::new(label)
                            .icon(Icon::new(icon))
                            .active(active_tab == tab)
                            .when(badge > 0, |item| {
                                item.suffix(move |_, cx| {
                                    views::soft_pill(format!("{badge}"), cx.theme().primary, cx)
                                })
                            })
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.run_app_action(move |app| app.select_tab(tab), cx);
                            }))
                    }),
            );

        let strategy_menu = SidebarMenu::new()
            .gap_0p5()
            .children(strategy_items.into_iter().map(|(tab, label, icon)| {
                SidebarMenuItem::new(label)
                    .icon(Icon::new(icon))
                    .active(active_tab == tab)
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.run_app_action(move |app| app.select_tab(tab), cx);
                    }))
            }));

        let pomo_pct = self.pomodoro.progress_pct();
        let pomo_clock = self.pomodoro.clock();
        let pomo_phase = self.pomodoro.phase.label(lang);
        let pomo_running = self.pomodoro.running;
        let sprints = self.pomodoro.completed_sprints;
        let listener_on = self.app.listener;
        let ai_badge = self.app.ai_badge.clone();

        Sidebar::new("studia-sidebar")
            .w(px(244.))
            .collapsible(SidebarCollapsible::Icon)
            .collapsed(collapsed)
            .header(SidebarHeader::new().child(if collapsed {
                h_flex()
                    .w_full()
                    .justify_center()
                    .child(
                        Icon::new(LucideIcon::BookOpen)
                            .small()
                            .text_color(cx.theme().primary),
                    )
                    .into_any_element()
            } else {
                h_flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .gap_2()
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
                                    .text_color(cx.theme().primary),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .text_sm()
                                    .font_bold()
                                    .text_color(cx.theme().foreground)
                                    .truncate()
                                    .child(active_course_name),
                            ),
                    )
                    .child(
                        Button::new("sidebar-index-btn")
                            .xsmall()
                            .ghost()
                            .flex_shrink_0()
                            .icon(LucideIcon::RefreshCw)
                            .tooltip(lang.pick("Notları İndeksle", "Index Sources"))
                            .disabled(busy)
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.run_app_action(|app| app.begin_index(), cx);
                            })),
                    )
                    .into_any_element()
            }))
            .child(SidebarGroup::new(lang.pick("Çalışma Akışı", "Study Flow")).child(study_menu))
            .child(
                SidebarGroup::new(lang.pick("Strateji & Analiz", "Strategy & Insights"))
                    .child(strategy_menu),
            )
            .when(!self.app.subjects.is_empty(), |sb| {
                sb.child(SidebarGroup::new(lang.pick("Dersler", "Courses")).child(courses_menu))
            })
            .when(!collapsed, |sb| {
                sb.footer(
                    SidebarFooter::new().child(
                        v_flex()
                            .w_full()
                            .gap_2()
                            .child(
                                views::subtle_card(cx).p_2p5().gap_2().child(
                                    h_flex()
                                        .items_center()
                                        .justify_between()
                                        .gap_2()
                                        .child(
                                            h_flex()
                                                .flex_1()
                                                .min_w_0()
                                                .items_center()
                                                .gap_2()
                                                .child(
                                                    ProgressCircle::new("pomo-ring")
                                                        .size(px(28.))
                                                        .value(pomo_pct)
                                                        .color(cx.theme().primary),
                                                )
                                                .child(
                                                    v_flex()
                                                        .min_w_0()
                                                        .child(
                                                            div()
                                                                .text_xs()
                                                                .font_bold()
                                                                .text_color(cx.theme().foreground)
                                                                .truncate()
                                                                .child(pomo_clock),
                                                        )
                                                        .child(
                                                            div()
                                                                .text_size(px(11.))
                                                                .text_color(
                                                                    cx.theme().muted_foreground,
                                                                )
                                                                .truncate()
                                                                .child(if sprints > 0 {
                                                                    format!(
                                                                        "{pomo_phase} · {sprints}x"
                                                                    )
                                                                } else {
                                                                    pomo_phase.to_string()
                                                                }),
                                                        ),
                                                ),
                                        )
                                        .child(
                                            h_flex()
                                                .flex_shrink_0()
                                                .gap_0p5()
                                                .child(
                                                    Button::new("pomo-toggle")
                                                        .xsmall()
                                                        .ghost()
                                                        .icon(if pomo_running {
                                                            LucideIcon::Pause
                                                        } else {
                                                            LucideIcon::Play
                                                        })
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.pomodoro.toggle();
                                                            cx.notify();
                                                        })),
                                                )
                                                .child(
                                                    Button::new("pomo-reset")
                                                        .xsmall()
                                                        .ghost()
                                                        .icon(LucideIcon::RotateCcw)
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.pomodoro.reset();
                                                            cx.notify();
                                                        })),
                                                )
                                                .child(
                                                    Button::new("pomo-switch")
                                                        .xsmall()
                                                        .ghost()
                                                        .icon(LucideIcon::Clock)
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.pomodoro.switch_phase();
                                                            cx.notify();
                                                        })),
                                                ),
                                        ),
                                ),
                            )
                            .child(
                                h_flex()
                                    .w_full()
                                    .min_w_0()
                                    .gap_1p5()
                                    .child(
                                        div().flex_1().min_w_0().overflow_hidden().child(
                                            Button::new("sidebar-ai-btn")
                                                .xsmall()
                                                .outline()
                                                .w_full()
                                                .icon(LucideIcon::SlidersHorizontal)
                                                .label(ai_badge)
                                                .on_click(cx.listener(|this, _, window, cx| {
                                                    this.open_ai_settings_dialog(window, cx);
                                                })),
                                        ),
                                    )
                                    .child(
                                        Button::new("sidebar-bot-btn")
                                            .xsmall()
                                            .flex_shrink_0()
                                            .map(|b| {
                                                if listener_on {
                                                    b.success()
                                                } else {
                                                    b.outline()
                                                }
                                            })
                                            .icon(LucideIcon::Bot)
                                            .tooltip(lang.pick(
                                                "Telegram Dinleyici (F2)",
                                                "Telegram Bot Listener (F2)",
                                            ))
                                            .on_click(cx.listener(|this, _, _, cx| {
                                                this.run_app_action(
                                                    |app| app.toggle_listener(),
                                                    cx,
                                                );
                                            })),
                                    ),
                            ),
                    ),
                )
            })
    }

    fn titlebar_interactive(id: &'static str) -> Stateful<Div> {
        h_flex()
            .id(id)
            .items_center()
            .flex_shrink_0()
            .occlude()
            .on_mouse_down(MouseButton::Left, |_, _, cx| {
                cx.stop_propagation();
            })
    }

    fn render_title_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let lang = self.app.lang;
        let course = self
            .app
            .subjects
            .get(self.app.selected)
            .map(|s| s.name.clone())
            .unwrap_or_else(|| "studia".into());
        let view_name = views::tab_title(self.app.tab, lang);
        let coach_mode = self.app.coach_mode;
        let dark = cx.theme().is_dark();

        let coach_dot_color = match coach_mode {
            CoachMode::On => cx.theme().success,
            CoachMode::Paused => cx.theme().warning,
            CoachMode::Off => cx.theme().muted_foreground.opacity(0.45),
        };
        let coach_tooltip = match coach_mode {
            CoachMode::On => lang.pick("Adaptif Koç: Açık (F3)", "Adaptive Coach: Active (F3)"),
            CoachMode::Paused => lang.pick(
                "Adaptif Koç: Duraklatıldı (F3)",
                "Adaptive Coach: Paused (F3)",
            ),
            CoachMode::Off => lang.pick("Adaptif Koç: Kapalı (F3)", "Adaptive Coach: Off (F3)"),
        };

        let omni_bg = if dark {
            cx.theme().secondary.opacity(0.65)
        } else {
            cx.theme().muted.opacity(0.75)
        };
        let shortcut_label = if cfg!(target_os = "macos") {
            "⌘K"
        } else {
            "Ctrl+K"
        };

        TitleBar::new().h(px(42.)).child(
            h_flex()
                .w_full()
                .h_full()
                .items_center()
                .justify_between()
                .gap_2()
                .px_2()
                .pt(px(2.))
                // Left: Sidebar toggle (occluded) + Brand & Breadcrumb (draggable)
                .child(
                    h_flex()
                        .flex_1()
                        .min_w_0()
                        .items_center()
                        .gap_2()
                        .overflow_hidden()
                        .when(!self.zen_mode, |row| {
                            row.child(
                                Self::titlebar_interactive("tb-sidebar-slot").child(
                                    SidebarToggleButton::new()
                                        .collapsed(self.sidebar_collapsed)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.sidebar_collapsed = !this.sidebar_collapsed;
                                            cx.notify();
                                        })),
                                ),
                            )
                        })
                        .child(
                            h_flex()
                                .flex_shrink_0()
                                .items_center()
                                .gap_1p5()
                                .child(div().size(px(8.)).rounded_full().bg(cx.theme().primary))
                                .child(
                                    div()
                                        .text_xs()
                                        .font_bold()
                                        .text_color(cx.theme().foreground)
                                        .child("studia"),
                                ),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_xs()
                                .text_color(cx.theme().muted_foreground)
                                .truncate()
                                .child(format!("› {course} › {view_name}")),
                        ),
                )
                // Center: Raycast-style Omni Command Trigger (occluded)
                .child(
                    Self::titlebar_interactive("tb-omni-slot").child(
                        h_flex()
                            .id("omni-command-trigger")
                            .test_support()
                            .h(px(28.))
                            .w(px(248.))
                            .px_2p5()
                            .items_center()
                            .justify_between()
                            .gap_2()
                            .rounded(cx.theme().radius)
                            .border_1()
                            .border_color(cx.theme().border)
                            .bg(omni_bg)
                            .cursor_pointer()
                            .hover(|s| {
                                s.bg(cx.theme().accent)
                                    .border_color(cx.theme().primary.opacity(0.45))
                            })
                            .on_click(cx.listener(|this, _, window, cx| {
                                this.open_command_palette(window, cx);
                            }))
                            .child(
                                h_flex()
                                    .flex_1()
                                    .min_w_0()
                                    .items_center()
                                    .gap_2()
                                    .child(
                                        Icon::new(IconName::Search)
                                            .xsmall()
                                            .text_color(cx.theme().muted_foreground),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .truncate()
                                            .text_xs()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(lang.pick(
                                                "Komut ara veya /çalıştır…",
                                                "Search commands…",
                                            )),
                                    ),
                            )
                            .child(views::kbd_chip(shortcut_label, false, cx)),
                    ),
                )
                // Right: Coach, Lang, Theme, Zen, Help (occluded)
                .child(
                    Self::titlebar_interactive("tb-right-slot")
                        .gap_1()
                        .child(
                            Button::new("tb-coach-btn")
                                .small()
                                .h(px(26.))
                                .map(|b| {
                                    if coach_mode == CoachMode::On {
                                        b.outline()
                                    } else {
                                        b.ghost()
                                    }
                                })
                                .tooltip(coach_tooltip)
                                .child(
                                    h_flex()
                                        .items_center()
                                        .gap_1p5()
                                        .child(
                                            div()
                                                .size(px(7.))
                                                .flex_shrink_0()
                                                .rounded_full()
                                                .bg(coach_dot_color),
                                        )
                                        .child(lang.pick("Koç", "Coach")),
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.run_app_action(|app| app.toggle_coach(), cx);
                                })),
                        )
                        .child(div().w(px(1.)).h(px(14.)).mx_0p5().bg(cx.theme().border))
                        .child(
                            Button::new("tb-lang-btn")
                                .small()
                                .ghost()
                                .h(px(26.))
                                .icon(LucideIcon::Globe)
                                .label(match lang {
                                    Lang::Tr => "TR",
                                    Lang::En => "EN",
                                })
                                .tooltip(lang.pick("Dil Değiştir (F4)", "Switch Language (F4)"))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.toggle_lang_live(window, cx);
                                })),
                        )
                        .child(
                            Button::new("tb-theme-btn")
                                .small()
                                .ghost()
                                .h(px(26.))
                                .icon(if self.dark_mode {
                                    LucideIcon::Sun
                                } else {
                                    LucideIcon::Moon
                                })
                                .tooltip(
                                    lang.pick("Açık / Koyu Tema (F6)", "Light / Dark Theme (F6)"),
                                )
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.toggle_theme(cx);
                                })),
                        )
                        .child(
                            Button::new("tb-zen-btn")
                                .small()
                                .h(px(26.))
                                .map(|b| {
                                    if self.zen_mode {
                                        b.primary()
                                    } else {
                                        b.ghost()
                                    }
                                })
                                .icon(if self.zen_mode {
                                    LucideIcon::Minimize2
                                } else {
                                    LucideIcon::Maximize2
                                })
                                .tooltip(lang.pick("Zen Modu (F11)", "Zen Focus Mode (F11)"))
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.zen_mode = !this.zen_mode;
                                    cx.notify();
                                })),
                        )
                        .child(
                            Button::new("tb-help-btn")
                                .small()
                                .ghost()
                                .h(px(26.))
                                .icon(LucideIcon::Info)
                                .tooltip(lang.pick(
                                    "Kısayollar & Komutlar (F1)",
                                    "Shortcuts & Commands (F1)",
                                ))
                                .on_click(cx.listener(|this, _, window, cx| {
                                    palette::open_help_sheet(this.app.lang, window, cx);
                                })),
                        ),
                ),
        )
    }

    fn render_status_bar(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let lang = self.app.lang;
        let busy = self.app.busy_status();
        let status_text = self.app.status.clone();
        let native_lang = self.app.native_lang.clone();
        let needs_notebook = busy.is_none() && self.app.needs_notebooklm_binding();

        StatusBar::new()
            .h(px(28.))
            .px_3()
            .py_0()
            .border_t_1()
            .border_color(cx.theme().status_bar_border)
            .bg(cx.theme().status_bar)
            .left(
                h_flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .gap_2()
                    .when_some(busy, |row, (label, elapsed, cancellable)| {
                        let secs = elapsed.as_secs();
                        let clock = format!("{:02}:{:02}", secs / 60, secs % 60);
                        row.child(
                            ProgressCircle::new("status-busy-ring")
                                .size(px(14.))
                                .color(cx.theme().primary)
                                .loading(true),
                        )
                        .child(ShimmerText::new(format!("{label}… {clock}")))
                        .when(cancellable, |r| {
                            r.child(
                                Button::new("status-cancel-btn")
                                    .xsmall()
                                    .danger()
                                    .outline()
                                    .label(lang.pick("İptal", "Cancel"))
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.run_app_action(|app| app.cancel_pending(), cx);
                                    })),
                            )
                        })
                    })
                    .when(needs_notebook, |row| {
                        row.child(
                            Button::new("notebooklm-link-course")
                                .xsmall()
                                .outline()
                                .label(
                                    lang.pick(
                                        "NotebookLM Defteri Seç",
                                        "Choose NotebookLM Notebook",
                                    ),
                                )
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.open_ai_settings_dialog(window, cx)
                                })),
                        )
                    })
                    .when(busy.is_none(), |row| {
                        row.child(
                            div()
                                .size(px(6.))
                                .flex_shrink_0()
                                .rounded_full()
                                .bg(cx.theme().success),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .text_xs()
                                .text_color(if status_text.is_empty() {
                                    cx.theme().muted_foreground
                                } else {
                                    cx.theme().foreground
                                })
                                .truncate()
                                .child(if status_text.is_empty() {
                                    lang.pick("Hazır", "Ready").to_string()
                                } else {
                                    status_text
                                }),
                        )
                    }),
            )
            .right(
                h_flex()
                    .flex_shrink_0()
                    .items_center()
                    .gap_3()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground)
                    .child(format!("{}: {native_lang}", lang.pick("Ana Dil", "Native")))
                    .child(SharedString::from(
                        lang.pick("F5 AI · F6 Tema · Ctrl+K", "F5 AI · F6 Theme · Ctrl+K"),
                    )),
            )
    }
}

impl Render for StudiaWorkspace {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let show_sidebar = !self.zen_mode;
        let show_status = !self.zen_mode || self.app.is_busy();
        let stage_key = self.app.tab
            | (usize::from(self.app.lesson.is_some()) << 8)
            | (usize::from(self.app.session.is_some()) << 9)
            | (usize::from(self.app.anki_session.is_some()) << 10)
            | (usize::from(self.app.deneme_chat.is_some()) << 11)
            | (usize::from(self.app.plan_chat.is_some()) << 12);

        let view_stage = EffectTransition::new(Duration::from_millis(150))
            .ease(ease_out_cubic)
            .fade(0.0, 1.0)
            .slide_y(px(5.), px(0.))
            .apply(
                div()
                    .size_full()
                    .child(views::render_active_view(self, window, cx)),
                ("active-view-stage", stage_key),
            );

        v_flex()
            .id("studia-workspace-root")
            .size_full()
            .track_focus(&self.focus_handle)
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .on_action(cx.listener(|this, _: &OpenPalette, window, cx| {
                this.open_command_palette(window, cx);
            }))
            .on_action(cx.listener(|this, _: &OpenSettings, window, cx| {
                this.open_ai_settings_dialog(window, cx);
            }))
            .on_action(cx.listener(|this, _: &OpenHelp, window, cx| {
                palette::open_help_sheet(this.app.lang, window, cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleTheme, _, cx| {
                this.toggle_theme(cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleLang, window, cx| {
                this.toggle_lang_live(window, cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleCoach, _, cx| {
                this.run_app_action(|app| app.toggle_coach(), cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleListener, _, cx| {
                this.run_app_action(|app| app.toggle_listener(), cx);
            }))
            .on_action(cx.listener(|this, _: &ToggleZen, _, cx| {
                this.zen_mode = !this.zen_mode;
                cx.notify();
            }))
            .on_action(cx.listener(|this, _: &IndexSources, _, cx| {
                this.run_app_action(|app| app.begin_index(), cx);
            }))
            .on_action(cx.listener(|this, _: &Tab1, _, cx| {
                this.run_app_action(|app| app.select_tab(4), cx);
            }))
            .on_action(cx.listener(|this, _: &Tab2, _, cx| {
                this.run_app_action(|app| app.select_tab(0), cx);
            }))
            .on_action(cx.listener(|this, _: &Tab3, _, cx| {
                this.run_app_action(|app| app.select_tab(1), cx);
            }))
            .on_action(cx.listener(|this, _: &Tab4, _, cx| {
                this.run_app_action(|app| app.select_tab(2), cx);
            }))
            .on_action(cx.listener(|this, _: &Tab5, _, cx| {
                this.run_app_action(|app| app.select_tab(ANKI_TAB), cx);
            }))
            .on_action(cx.listener(|this, _: &Tab6, _, cx| {
                this.run_app_action(|app| app.select_tab(DENEME_TAB), cx);
            }))
            .on_action(cx.listener(|this, _: &Tab7, _, cx| {
                this.run_app_action(|app| app.select_tab(PLAN_TAB), cx);
            }))
            .on_action(cx.listener(|this, _: &Tab8, _, cx| {
                this.run_app_action(|app| app.select_tab(3), cx);
            }))
            .on_key_down(cx.listener(Self::handle_window_key))
            .child(self.render_title_bar(cx))
            .child(
                h_flex()
                    .flex_1()
                    .min_h_0()
                    .when(show_sidebar, |row| row.child(self.render_sidebar(cx)))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h_full()
                            .overflow_hidden()
                            .child(view_stage),
                    ),
            )
            .when(show_status, |col| col.child(self.render_status_bar(cx)))
    }
}
