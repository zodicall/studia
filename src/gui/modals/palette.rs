use crate::app::{ANKI_TAB, DENEME_TAB, PLAN_TAB};
use crate::gui::views::{kbd_chip, soft_pill, subtle_card};
use crate::gui::workspace::StudiaWorkspace;
use crate::i18n::Lang;
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::{
    ActiveTheme as _, Icon, IconName, IndexPath, Sizable as _, StyledExt as _, WindowExt as _,
    button::{Button, ButtonVariants as _},
    command::{Command, CommandGroup, CommandItem, CommandState},
    h_flex,
    kbd::Kbd,
    scroll::ScrollableElement as _,
    v_flex,
};
use gpui_kit::{
    AppContext as _, Context, Entity, InteractiveElement as _, IntoElement, Keystroke,
    ParentElement as _, Render, Styled as _, WeakEntity, Window, div, prelude::FluentBuilder as _,
    px,
};
use std::cell::RefCell;
use std::rc::Rc;

type PaletteCallback = Rc<dyn Fn(&WeakEntity<StudiaWorkspace>, &mut Window, &mut gpui_kit::App)>;

struct PaletteEntry {
    label: String,
    keywords: &'static str,
    icon: IconName,
    shortcut: Option<&'static str>,
    callback: PaletteCallback,
}

pub struct PaletteSpec {
    group_nav: Vec<PaletteEntry>,
    group_actions: Vec<PaletteEntry>,
    group_courses: Vec<PaletteEntry>,
}

pub fn build_palette_spec(ws: &StudiaWorkspace) -> PaletteSpec {
    let lang = ws.app.lang;
    let mod_key = if cfg!(target_os = "macos") {
        "⌘"
    } else {
        "Ctrl+"
    };

    let nav_items: Vec<(String, usize, IconName, &'static str)> = vec![
        (
            lang.pick("Bugün Kokpiti", "Today Cockpit").into(),
            4,
            IconName::Calendar,
            "1",
        ),
        (
            lang.pick("AI Eğitmen", "AI Tutor").into(),
            0,
            IconName::Bot,
            "2",
        ),
        (
            lang.pick("Quiz Arenası", "Quiz Arena").into(),
            1,
            IconName::CircleCheck,
            "3",
        ),
        (
            lang.pick("Tekrar Kuyruğu", "Due Review").into(),
            2,
            IconName::RotateCw,
            "4",
        ),
        (
            lang.pick("FSRS Kartları", "FSRS Cards").into(),
            ANKI_TAB,
            IconName::BookOpen,
            "5",
        ),
        (
            lang.pick("Denemeler & Koç", "Mock Exams").into(),
            DENEME_TAB,
            IconName::Star,
            "6",
        ),
        (
            lang.pick("Plan Stüdyosu", "Plan Studio").into(),
            PLAN_TAB,
            IconName::Map,
            "7",
        ),
        (
            lang.pick("Analitik", "Analytics").into(),
            3,
            IconName::ChartPie,
            "8",
        ),
    ];

    let sc = |n: &'static str| -> &'static str {
        match (cfg!(target_os = "macos"), n) {
            (true, "1") => "⌘1",
            (true, "2") => "⌘2",
            (true, "3") => "⌘3",
            (true, "4") => "⌘4",
            (true, "5") => "⌘5",
            (true, "6") => "⌘6",
            (true, "7") => "⌘7",
            (true, "8") => "⌘8",
            (false, "1") => "Ctrl+1",
            (false, "2") => "Ctrl+2",
            (false, "3") => "Ctrl+3",
            (false, "4") => "Ctrl+4",
            (false, "5") => "Ctrl+5",
            (false, "6") => "Ctrl+6",
            (false, "7") => "Ctrl+7",
            _ => "Ctrl+8",
        }
    };
    let _ = mod_key;

    let group_nav = nav_items
        .into_iter()
        .map(|(label, tab, icon, num)| {
            let cb: PaletteCallback = Rc::new(move |weak, _, cx| {
                let _ = weak.update(cx, |ws, cx| {
                    ws.run_app_action(move |app| app.select_tab(tab), cx);
                });
            });
            PaletteEntry {
                label,
                keywords: "tab go view",
                icon,
                shortcut: Some(sc(num)),
                callback: cb,
            }
        })
        .collect();

    let group_actions = vec![
        PaletteEntry {
            label: lang
                .pick("Tema Değiştir (Açık / Koyu)", "Toggle Theme (Light / Dark)")
                .into(),
            keywords: "theme dark light sun moon f6",
            icon: IconName::Palette,
            shortcut: Some("F6"),
            callback: Rc::new(|weak, _, cx| {
                let _ = weak.update(cx, |ws, cx| ws.toggle_theme(cx));
            }),
        },
        PaletteEntry {
            label: lang
                .pick("Dil Değiştir (TR ↔ EN)", "Switch Language (TR ↔ EN)")
                .into(),
            keywords: "lang language tr en f4",
            icon: IconName::Globe,
            shortcut: Some("F4"),
            callback: Rc::new(|weak, window, cx| {
                let _ = weak.update(cx, |ws, cx| {
                    ws.toggle_lang_live(window, cx);
                });
            }),
        },
        PaletteEntry {
            label: lang.pick("Zen Odak Modu", "Toggle Zen Focus Mode").into(),
            keywords: "zen focus fullscreen f11",
            icon: IconName::Maximize,
            shortcut: Some("F11"),
            callback: Rc::new(|weak, _, cx| {
                let _ = weak.update(cx, |ws, cx| {
                    ws.zen_mode = !ws.zen_mode;
                    cx.notify();
                });
            }),
        },
        PaletteEntry {
            label: lang.pick("AI Koçu Aç / Kapat", "Toggle AI Coach").into(),
            keywords: "coach f3",
            icon: IconName::Bot,
            shortcut: Some("F3"),
            callback: Rc::new(|weak, _, cx| {
                let _ = weak.update(cx, |ws, cx| {
                    ws.run_app_action(|app| app.toggle_coach(), cx);
                });
            }),
        },
        PaletteEntry {
            label: lang
                .pick("AI Sağlayıcı & Model Ayarları", "Open AI & Model Settings")
                .into(),
            keywords: "ai settings model key f5",
            icon: IconName::Settings2,
            shortcut: Some("F5"),
            callback: Rc::new(|weak, window, cx| {
                let _ = weak.update(cx, |ws, cx| {
                    ws.open_ai_settings_dialog(window, cx);
                });
            }),
        },
        PaletteEntry {
            label: lang.pick("Kaynakları İndeksle", "Index Local Notes").into(),
            keywords: "index resources pdf",
            icon: IconName::RefreshCw,
            shortcut: None,
            callback: Rc::new(|weak, _, cx| {
                let _ = weak.update(cx, |ws, cx| {
                    ws.run_app_action(|app| app.begin_index(), cx);
                });
            }),
        },
        PaletteEntry {
            label: lang
                .pick(
                    "Örnek Çevrimdışı Quiz (/test)",
                    "Run Offline Sample Quiz (/test)",
                )
                .into(),
            keywords: "test sample quiz",
            icon: IconName::Play,
            shortcut: None,
            callback: Rc::new(|weak, _, cx| {
                let _ = weak.update(cx, |ws, cx| {
                    ws.run_app_action(|app| app.start_sample_quiz(), cx);
                });
            }),
        },
        PaletteEntry {
            label: lang
                .pick(
                    "Vadesi Gelen Tekrarları Başlat (/review)",
                    "Start Due Reviews (/review)",
                )
                .into(),
            keywords: "review tekrar",
            icon: IconName::RotateCw,
            shortcut: None,
            callback: Rc::new(|weak, _, cx| {
                let _ = weak.update(cx, |ws, cx| {
                    ws.run_app_action(|app| app.start_due_review(10, false), cx);
                });
            }),
        },
        PaletteEntry {
            label: lang
                .pick(
                    "FSRS Kart Çalışmasını Başlat",
                    "Start FSRS Flashcard Review",
                )
                .into(),
            keywords: "fsrs cards anki",
            icon: IconName::BookOpen,
            shortcut: None,
            callback: Rc::new(|weak, _, cx| {
                let _ = weak.update(cx, |ws, cx| {
                    ws.run_app_action(
                        |app| {
                            app.select_tab(ANKI_TAB)?;
                            app.start_anki_review()
                        },
                        cx,
                    );
                });
            }),
        },
    ];

    let group_courses = ws
        .app
        .subjects
        .iter()
        .enumerate()
        .map(|(idx, subj)| {
            let label = match lang {
                Lang::Tr => format!("Ders: {} ({} soru)", subj.name, subj.questions),
                Lang::En => format!("Course: {} ({} Qs)", subj.name, subj.questions),
            };
            let cb: PaletteCallback = Rc::new(move |weak, _, cx| {
                let _ = weak.update(cx, |ws, cx| {
                    ws.run_app_action(move |app| app.select_subject_by_index(idx), cx);
                });
            });
            PaletteEntry {
                label,
                keywords: "course subject switch",
                icon: IconName::FolderOpen,
                shortcut: None,
                callback: cb,
            }
        })
        .collect();

    PaletteSpec {
        group_nav,
        group_actions,
        group_courses,
    }
}

fn build_palette_item(entry: &PaletteEntry) -> CommandItem {
    let label = entry.label.clone();
    let icon = entry.icon.clone();
    let shortcut = entry.shortcut;
    CommandItem::new()
        .label(label.clone())
        .keywords([entry.keywords])
        .child(move |_, cx| {
            h_flex()
                .w_full()
                .flex_1()
                .min_w_0()
                .items_center()
                .justify_between()
                .gap_3()
                .child(
                    h_flex()
                        .flex_1()
                        .min_w_0()
                        .items_center()
                        .gap_2p5()
                        .child(
                            Icon::new(icon.clone())
                                .small()
                                .flex_shrink_0()
                                .text_color(cx.theme().muted_foreground),
                        )
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .text_sm()
                                .text_color(cx.theme().foreground)
                                .child(label.clone()),
                        ),
                )
                .when_some(shortcut, |row, sc| row.child(kbd_chip(sc, false, cx)))
        })
}

struct PaletteModalView {
    workspace: WeakEntity<StudiaWorkspace>,
    state: Entity<CommandState>,
    spec: PaletteSpec,
    query: Rc<RefCell<String>>,
    focus_once: Rc<RefCell<bool>>,
}

impl Render for PaletteModalView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if *self.focus_once.borrow() {
            *self.focus_once.borrow_mut() = false;
            self.state.update(cx, |s, cx| s.focus(window, cx));
        }

        let lang = self
            .workspace
            .read_with(cx, |ws, _| ws.app.lang)
            .unwrap_or(Lang::En);

        let nav_group = CommandGroup::new()
            .label(lang.pick("Stüdyo Görünümleri", "Studio Views"))
            .items(self.spec.group_nav.iter().map(build_palette_item));
        let actions_group = CommandGroup::new()
            .label(lang.pick("Hızlı Eylemler", "Quick Actions"))
            .items(self.spec.group_actions.iter().map(build_palette_item));
        let courses_group = CommandGroup::new()
            .label(lang.pick("Dersler", "Courses"))
            .items(self.spec.group_courses.iter().map(build_palette_item));

        let nav_cbs: Vec<PaletteCallback> = self
            .spec
            .group_nav
            .iter()
            .map(|x| x.callback.clone())
            .collect();
        let act_cbs: Vec<PaletteCallback> = self
            .spec
            .group_actions
            .iter()
            .map(|x| x.callback.clone())
            .collect();
        let crs_cbs: Vec<PaletteCallback> = self
            .spec
            .group_courses
            .iter()
            .map(|x| x.callback.clone())
            .collect();

        let ws_confirm = self.workspace.clone();
        let ws_empty = self.workspace.clone();
        let query_track = self.query.clone();
        let query_empty = self.query.clone();

        Command::new(&self.state)
            .bordered(false)
            .max_h(px(420.))
            .placeholder(lang.pick(
                "Komut ara, derse geç veya /quiz /anlat yaz…",
                "Search commands, courses, or run /quiz /explain…",
            ))
            .group(nav_group)
            .group(actions_group)
            .when(!self.spec.group_courses.is_empty(), |c| {
                c.group(courses_group)
            })
            .on_query(move |q, _, _| {
                *query_track.borrow_mut() = q.to_string();
            })
            .on_confirm(move |index: IndexPath, window, cx| {
                let cb = match index.section {
                    0 => nav_cbs.get(index.row).cloned(),
                    1 => act_cbs.get(index.row).cloned(),
                    2 => crs_cbs.get(index.row).cloned(),
                    _ => None,
                };
                window.close_dialog(cx);
                if let Some(cb) = cb {
                    cb(&ws_confirm, window, cx);
                }
            })
            .on_cancel(|window, cx| {
                window.close_dialog(cx);
            })
            .empty(move |_, _, cx| {
                let typed = query_empty.borrow().trim().to_string();
                let ws_run = ws_empty.clone();
                v_flex()
                    .p_4()
                    .gap_2()
                    .items_center()
                    .child(
                        div()
                            .text_xs()
                            .text_color(cx.theme().muted_foreground)
                            .child(lang.pick("Eşleşen kısayol yok.", "No matching shortcut.")),
                    )
                    .when(!typed.is_empty(), |col| {
                        let typed_btn = typed.clone();
                        col.child(
                            Button::new("palette-run-raw")
                                .small()
                                .primary()
                                .icon(LucideIcon::SendHorizontal)
                                .label(match lang {
                                    Lang::Tr => format!("Çalıştır: {typed}"),
                                    Lang::En => format!("Run: {typed}"),
                                })
                                .on_click(move |_, window, cx| {
                                    let text = typed_btn.clone();
                                    window.close_dialog(cx);
                                    let _ = ws_run.update(cx, |ws, cx| {
                                        ws.run_app_action(
                                            move |app| app.run_slash_or_ask(&text),
                                            cx,
                                        );
                                    });
                                }),
                        )
                    })
            })
    }
}

pub fn open_command_palette_with(
    weak: WeakEntity<StudiaWorkspace>,
    _lang: Lang,
    spec: PaletteSpec,
    window: &mut Window,
    cx: &mut gpui_kit::App,
) {
    let palette_view = cx.new(|cx| PaletteModalView {
        workspace: weak,
        state: cx.new(|cx| CommandState::new(window, cx)),
        spec,
        query: Rc::new(RefCell::new(String::new())),
        focus_once: Rc::new(RefCell::new(true)),
    });

    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .close_button(false)
            .p_0()
            .width(px(580.))
            .child(palette_view.clone())
    });
}

pub fn open_help_sheet(lang: Lang, window: &mut Window, cx: &mut gpui_kit::App) {
    let shortcuts: Vec<(&str, &str)> = vec![
        ("ctrl-k", lang.pick("Komut Paleti", "Command Palette")),
        ("f1", lang.pick("Yardım Paneli", "Help & Shortcuts")),
        ("f2", lang.pick("Telegram Dinleyici", "Telegram Listener")),
        ("f3", lang.pick("AI Koçu Aç/Kapat", "Toggle AI Coach")),
        (
            "f4",
            lang.pick("Dil Değiştir (TR ↔ EN)", "Switch Language (TR ↔ EN)"),
        ),
        (
            "f5",
            lang.pick("AI & Model Ayarları", "AI & Model Settings"),
        ),
        (
            "f6",
            lang.pick("Açık / Koyu Tema", "Toggle Light / Dark Theme"),
        ),
        ("f11", lang.pick("Zen Odak Modu", "Zen Focus Mode")),
        (
            "space",
            lang.pick("FSRS Kart Cevabını Aç", "Reveal FSRS Card"),
        ),
        (
            "1",
            lang.pick("FSRS: Hatırlamadım / Seçenek A", "FSRS: Again / Choice A"),
        ),
        (
            "2",
            lang.pick("FSRS: Hatırladım / Seçenek B", "FSRS: Good / Choice B"),
        ),
        ("t", lang.pick("Geri Bildirimi Çevir", "Translate Feedback")),
        ("c", lang.pick("Cuotiben Hata Analizi", "Cuotiben Analysis")),
        (
            "escape",
            lang.pick("AI İşini / Oturumu İptal Et", "Cancel AI Job / End Session"),
        ),
    ];

    let slash_cmds: Vec<(&str, &str)> = vec![
        (
            "/quiz [topic n]",
            lang.pick("Yeni AI quizi başlat", "Generate AI quiz"),
        ),
        (
            "/review [n] [exact]",
            lang.pick("Tekrar kuyruğunu çöz", "Start due review"),
        ),
        (
            "/explain <topic>",
            lang.pick("Konuyu sıfırdan anlat", "Teach topic in depth"),
        ),
        (
            "/exam [n]",
            lang.pick("Tam deneme sınavı başlat", "Start timed mock exam"),
        ),
        (
            "/anki · /flashcards",
            lang.pick("FSRS kart stüdyosu / üret", "FSRS deck / generate"),
        ),
        (
            "/plan [create | edit | day N]",
            lang.pick("Çalışma planını yönet", "Manage study plan"),
        ),
        (
            "/ai · /lang <tr|en>",
            lang.pick("AI ayarları veya dil", "AI settings or language"),
        ),
        (
            "/courses · /mistakes · /test",
            lang.pick("Dersler, hatalar veya örnek", "Courses, mistakes, sample"),
        ),
    ];

    window.open_sheet(cx, move |sheet, _, cx| {
        sheet
            .title(lang.pick("Kısayollar & Komutlar", "Shortcuts & Commands"))
            .size(px(440.))
            .child(
                div()
                    .id("help-sheet-scroll")
                    .size_full()
                    .overflow_y_scrollbar()
                    .child(
                        v_flex()
                            .gap_4()
                            .child(
                                subtle_card(cx)
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_semibold()
                                            .text_color(cx.theme().foreground)
                                            .child(
                                                lang.pick(
                                                    "Klavye Kısayolları",
                                                    "Keyboard Shortcuts",
                                                ),
                                            ),
                                    )
                                    .children(shortcuts.iter().map(|(keys, desc)| {
                                        h_flex()
                                            .items_center()
                                            .justify_between()
                                            .gap_2()
                                            .py_1()
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .truncate()
                                                    .text_xs()
                                                    .text_color(cx.theme().foreground)
                                                    .child(*desc),
                                            )
                                            .child(
                                                Kbd::new(
                                                    Keystroke::parse(keys).unwrap_or_default(),
                                                )
                                                .outline(),
                                            )
                                    })),
                            )
                            .child(
                                subtle_card(cx)
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_semibold()
                                            .text_color(cx.theme().foreground)
                                            .child(lang.pick(
                                                "Slash Komutları (AI Eğitmen & ⌘K)",
                                                "Slash Commands (AI Tutor & ⌘K)",
                                            )),
                                    )
                                    .children(slash_cmds.iter().map(|(cmd, desc)| {
                                        h_flex()
                                            .items_center()
                                            .justify_between()
                                            .gap_2()
                                            .py_1()
                                            .child(soft_pill(*cmd, cx.theme().primary, cx))
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .truncate()
                                                    .text_xs()
                                                    .text_right()
                                                    .text_color(cx.theme().muted_foreground)
                                                    .child(*desc),
                                            )
                                    })),
                            ),
                    ),
            )
    });
}
