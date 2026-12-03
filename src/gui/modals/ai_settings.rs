use crate::config::{AiEffort, AiProvider};
use crate::gui::views::{soft_pill, subtle_card};
use crate::gui::workspace::StudiaWorkspace;
use crate::i18n::{Lang, NATIVE_LANGUAGE_PRESETS};
use crate::modals::{AiSettingsModal, Modal, NotebookLmCourseAction};
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::{
    ActiveTheme as _, Disableable as _, Icon, Sizable as _, StyledExt as _, WindowExt as _,
    alert::{Alert, AlertVariant},
    button::{Button, ButtonVariants as _},
    dialog::{DialogAction, DialogClose, DialogFooter},
    h_flex,
    input::{Input, InputEvent, InputState},
    scroll::ScrollableElement as _,
    v_flex,
};
use gpui_kit::{
    AppContext as _, Context, Entity, InteractiveElement as _, IntoElement, ParentElement as _,
    Render, Styled as _, Subscription, WeakEntity, Window, div, prelude::FluentBuilder as _, px,
};

pub struct AiSettingsDialog {
    workspace: WeakEntity<StudiaWorkspace>,
    native_input: Entity<InputState>,
    model_input: Entity<InputState>,
    translate_model_input: Entity<InputState>,
    base_url_input: Entity<InputState>,
    gemini_key_input: Entity<InputState>,
    openai_key_input: Entity<InputState>,
    custom_cmd_input: Entity<InputState>,
    timeout_input: Entity<InputState>,
    notebooklm_inputs: Vec<Entity<InputState>>,
    _subscriptions: Vec<Subscription>,
}

impl AiSettingsDialog {
    pub fn new(
        workspace: WeakEntity<StudiaWorkspace>,
        initial: &AiSettingsModal,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let native_val = initial.native_lang.clone();
        let model_val = initial.model.clone();
        let translate_model_val = initial.translate_model.clone();
        let base_url_val = initial.base_url.clone();
        let custom_val = initial.custom_cmd.clone();
        let timeout_val = initial.timeout_secs.clone();
        let gem_ph = initial.gemini_key_masked.clone();
        let oai_ph = initial.openai_key_masked.clone();

        let native_input = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value(native_val)
                .placeholder("Türkçe / English / Deutsch")
        });
        let model_input = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value(model_val)
                .placeholder("provider default")
        });
        let translate_model_input = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value(translate_model_val)
                .placeholder("Auto (gemini-4-hydrogen)")
        });
        let base_url_input = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value(base_url_val)
                .placeholder("http://localhost:11434/v1")
        });
        let gemini_key_input = cx.new(|cx| {
            InputState::new(window, cx)
                .masked(true)
                .placeholder(gem_ph.unwrap_or_else(|| "GEMINI_API_KEY".into()))
        });
        let openai_key_input = cx.new(|cx| {
            InputState::new(window, cx)
                .masked(true)
                .placeholder(oai_ph.unwrap_or_else(|| "OPENAI_API_KEY".into()))
        });
        let custom_cmd_input = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value(custom_val)
                .placeholder("cmd {prompt_file} {schema_file}")
        });
        let timeout_input = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value(timeout_val)
                .placeholder("180")
        });

        let mut subs = Vec::new();
        for (idx, entity) in [
            &native_input,
            &model_input,
            &translate_model_input,
            &base_url_input,
            &gemini_key_input,
            &openai_key_input,
            &custom_cmd_input,
            &timeout_input,
        ]
        .into_iter()
        .enumerate()
        {
            let ws = workspace.clone();
            let input_clone = entity.clone();
            subs.push(cx.subscribe(entity, move |_, _, event: &InputEvent, cx| {
                if matches!(event, InputEvent::Change) {
                    let val = input_clone.read(cx).value().to_string();
                    let _ = ws.update(cx, |ws, cx| {
                        if let Some(Modal::AiSettings(m)) = ws.app.modal.as_mut() {
                            match idx {
                                0 => m.native_lang = val,
                                1 => m.model = val,
                                2 => m.translate_model = val,
                                3 => m.base_url = val,
                                4 => {
                                    m.gemini_key_dirty = true;
                                    m.gemini_key_input = val;
                                }
                                5 => {
                                    m.openai_key_dirty = true;
                                    m.openai_key_input = val;
                                }
                                6 => m.custom_cmd = val,
                                7 => m.timeout_secs = val,
                                _ => {}
                            }
                            m.error = None;
                            cx.notify();
                        }
                    });
                }
            }));
        }

        let notebooklm_inputs = crate::notebooklm::SETTINGS
            .iter()
            .map(|&(key, _, _)| {
                let value = initial
                    .notebooklm_settings
                    .get(key)
                    .cloned()
                    .unwrap_or_default();
                let input = cx.new(|cx| InputState::new(window, cx).default_value(value));
                let ws = workspace.clone();
                subs.push(
                    cx.subscribe(&input, move |_, input, event: &InputEvent, cx| {
                        if matches!(event, InputEvent::Change) {
                            let value = input.read(cx).value().to_string();
                            let _ = ws.update(cx, |ws, cx| {
                                if let Some(Modal::AiSettings(m)) = ws.app.modal.as_mut() {
                                    m.notebooklm_settings.insert(key.into(), value);
                                    if let Some(course) = m.notebooklm_course.as_mut() {
                                        course.previewed = false;
                                    }
                                    m.error = None;
                                    cx.notify();
                                }
                            });
                        }
                    }),
                );
                input
            })
            .collect();
        Self {
            workspace,
            native_input,
            model_input,
            translate_model_input,
            base_url_input,
            gemini_key_input,
            openai_key_input,
            custom_cmd_input,
            timeout_input,
            notebooklm_inputs,
            _subscriptions: subs,
        }
    }

    pub fn try_save_ws(workspace: &WeakEntity<StudiaWorkspace>, cx: &mut gpui_kit::App) -> bool {
        let mut keep_open = false;
        let _ = workspace.update(cx, |ws, cx| {
            if let Some(Modal::AiSettings(mut modal)) = ws.app.modal.take() {
                match ws.app.save_ai_settings(&mut modal) {
                    Ok(true) => {
                        ws.app.modal = Some(Modal::AiSettings(modal));
                        keep_open = true;
                    }
                    Ok(false) => {
                        keep_open = false;
                    }
                    Err(err) => {
                        modal.error = Some(crate::config::redact_error(ws.app.root(), &err));
                        ws.app.modal = Some(Modal::AiSettings(modal));
                        keep_open = true;
                    }
                }
                cx.notify();
            }
        });
        !keep_open
    }

    fn course_action(
        workspace: &WeakEntity<StudiaWorkspace>,
        action: NotebookLmCourseAction,
        cx: &mut gpui_kit::App,
    ) {
        let _ = workspace.update(cx, |ws, cx| {
            ws.run_app_action(
                |app| {
                    let Some(Modal::AiSettings(mut modal)) = app.modal.take() else {
                        return Ok(());
                    };
                    let result = app.trigger_notebooklm_course(&mut modal, action);
                    app.modal = Some(Modal::AiSettings(modal));
                    result
                },
                cx,
            );
        });
    }
}

impl Render for AiSettingsDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some((lang, modal_snapshot, busy)) = self
            .workspace
            .read_with(cx, |ws, _| {
                if let Some(Modal::AiSettings(m)) = ws.app.modal.as_ref() {
                    Some((ws.app.lang, (**m).clone(), ws.app.is_busy()))
                } else {
                    None
                }
            })
            .ok()
            .flatten()
        else {
            return div().into_any_element();
        };

        let active_provider = modal_snapshot.provider();
        let active_effort = modal_snapshot.effort();
        let active_translate_effort = modal_snapshot.translate_effort();
        let suggested_models = modal_snapshot.suggested_models_for(active_provider);
        let can_refresh_models = matches!(active_provider, AiProvider::Agy | AiProvider::Auto);
        let ws = self.workspace.clone();

        div()
            .id("ai-settings-scroll")
            .max_h(px(430.))
            .overflow_y_scrollbar()
            .pr_2()
            .child(
                v_flex()
                    .gap_4()
                    .when(!modal_snapshot.env_overrides.is_empty(), |col| {
                        let vars = modal_snapshot.env_overrides.join(", ");
                        col.child(
                            Alert::new(
                                "ai-env-override-warn",
                                match lang {
                                    Lang::Tr => format!(
                                        "Ortam değişkeni geçersiz kılıyor: {vars}. .env kaydı bunları ezmez."
                                    ),
                                    Lang::En => format!(
                                        "Process env overrides active: {vars}. Saving .env will not override them."
                                    ),
                                },
                            )
                            .with_variant(AlertVariant::Warning),
                        )
                    })
                    .when_some(modal_snapshot.error.clone(), |col, err| {
                        col.child(Alert::new("ai-settings-err", err).with_variant(AlertVariant::Error))
                    })
                    // Native Study Language
                    .child(
                        subtle_card(cx)
                            .child(
                                div()
                                    .text_xs()
                                    .font_semibold()
                                    .text_color(cx.theme().foreground)
                                    .child(lang.pick(
                                        "Çalışma Açıklamaları Ana Dili",
                                        "Native Language for Study Explanations",
                                    )),
                            )
                            .child(Input::new(&self.native_input).id("ai-native-lang-input"))
                            .child(
                                h_flex().gap_1p5().flex_wrap().children(
                                    NATIVE_LANGUAGE_PRESETS.iter().enumerate().map(|(i, &preset)| {
                                        let active = modal_snapshot
                                            .native_lang
                                            .trim()
                                            .eq_ignore_ascii_case(preset);
                                        let ws = ws.clone();
                                        let input = self.native_input.clone();
                                        Button::new(("native-preset", i))
                                            .xsmall()
                                            .map(|b| if active { b.primary() } else { b.outline() })
                                            .label(preset)
                                            .on_click(move |_, window, cx| {
                                                input.update(cx, |s, cx| {
                                                    s.set_value(preset, window, cx);
                                                });
                                                let _ = ws.update(cx, |ws, cx| {
                                                    if let Some(Modal::AiSettings(m)) =
                                                        ws.app.modal.as_mut()
                                                    {
                                                        m.native_lang = preset.to_string();
                                                        cx.notify();
                                                    }
                                                });
                                            })
                                    }),
                                ),
                            ),
                    )
                    // AI Provider Selector + Live Probe Badges
                    .child(
                        subtle_card(cx)
                            .child(
                                div()
                                    .text_xs()
                                    .font_semibold()
                                    .text_color(cx.theme().foreground)
                                    .child(lang.pick("AI Sağlayıcı", "AI Provider")),
                            )
                            .child(
                                h_flex().gap_1p5().flex_wrap().children(
                                    AiProvider::ALL.iter().enumerate().map(|(idx, &prov)| {
                                        let active = idx == modal_snapshot.provider_idx;
                                        let ws = ws.clone();
                                        Button::new(("ai-provider-pill", idx))
                                            .small()
                                            .map(|b| if active { b.primary() } else { b.outline() })
                                            .label(prov.display_name(lang))
                                            .on_click(move |_, _, cx| {
                                                let _ = ws.update(cx, |ws, cx| {
                                                    if let Some(Modal::AiSettings(m)) =
                                                        ws.app.modal.as_mut()
                                                    {
                                                        m.provider_idx = idx;
                                                        if let Ok(draft) = m.build_config() {
                                                            m.statuses = crate::ai::probe_providers(
                                                                &draft,
                                                                ws.app.lang,
                                                            );
                                                        }
                                                        m.error = None;
                                                        cx.notify();
                                                    }
                                                });
                                            })
                                    }),
                                ),
                            )
                            .child(
                                h_flex().gap_1p5().flex_wrap().children(
                                    modal_snapshot.statuses.iter().map(|st| {
                                        soft_pill(
                                            format!("{}: {}", st.provider.as_env_str(), st.detail),
                                            if st.ready {
                                                cx.theme().success
                                            } else {
                                                cx.theme().muted_foreground
                                            },
                                            cx,
                                        )
                                    }),
                                ),
                            ),
                    )
                    .when(active_provider == AiProvider::NotebookLm, |col| {
                        col.when_some(modal_snapshot.notebooklm_course.as_ref(), |col, course| {
                            let selected = course.linked.as_deref().map(|id| {
                                course.notebooks.iter().find(|notebook| notebook.id == id).map_or(id, |notebook| notebook.title.as_str())
                            });
                            let action_button = |id, label, action: fn() -> NotebookLmCourseAction, disabled| {
                                let workspace = ws.clone();
                                Button::new(id).small().outline().label(label).disabled(disabled)
                                    .on_click(move |_, _, cx| Self::course_action(&workspace, action(), cx))
                            };
                            col.child(subtle_card(cx)
                                .child(div().text_sm().font_semibold().child(format!("{} · {}", lang.pick("Ders defteri", "Course notebook"), course.subject)))
                                .child(div().text_xs().child(selected.unwrap_or(lang.pick("Defter seçilmedi", "No notebook selected")).to_owned()))
                                .child(h_flex().gap_2().flex_wrap()
                                    .child(action_button("notebooklm-list", lang.pick("Defterleri Getir", "Load Notebooks"), || NotebookLmCourseAction::List, busy))
                                    .child(action_button("notebooklm-create", lang.pick("Yeni Defter Oluştur", "Create Notebook"), || NotebookLmCourseAction::Create, busy || selected.is_some()))
                                    .child(action_button("notebooklm-preview", lang.pick("Kaynakları Önizle", "Preview Sources"), || NotebookLmCourseAction::Preview, busy || selected.is_none()))
                                    .when(course.previewed, |row| row.child(action_button("notebooklm-upload", lang.pick("Ders Kaynaklarını Yükle", "Upload Course Sources"), || NotebookLmCourseAction::Upload, busy)))
                                )
                                .children(course.notebooks.iter().enumerate().map(|(index, notebook)| {
                                    let workspace = ws.clone();
                                    let id = notebook.id.clone();
                                    let linked = course.linked.as_deref() == Some(id.as_str());
                                    h_flex().min_w_0().gap_2()
                                        .child(div().flex_1().min_w_0().truncate().text_xs().child(notebook.title.clone()))
                                        .child(Button::new(("notebooklm-bind", index)).small().outline()
                                            .label(if linked { lang.pick("Bağlı", "Linked") } else { lang.pick("Bağla", "Link") })
                                            .disabled(busy || linked)
                                            .on_click(move |_, _, cx| Self::course_action(&workspace, NotebookLmCourseAction::Bind(id.clone()), cx)))
                                }))
                                .when_some(course.feedback.clone(), |card, feedback| {
                                    card.child(v_flex().children(feedback.lines().map(|line| div().text_xs().child(line.to_owned()))))
                                }))
                        }).child(subtle_card(cx)
                            .child(div().text_sm().font_semibold().child("NotebookLM MCP"))
                            .child(div().text_xs().child(lang.pick(
                                "Planla, Quiz, Kartlar ve Koç seçili dersin defterini kullanır.",
                                "Plans, quizzes, cards, and coaching use the selected course notebook.",
                            )))
                            .child(v_flex().gap_2().children(crate::notebooklm::SETTINGS.iter()
                                .zip(&self.notebooklm_inputs).map(|(&(key, tr, en), input)| {
                                    v_flex().gap_1().child(div().text_xs().child(lang.pick(tr,en)))
                                        .child(Input::new(input).id(key))
                                }))))
                    })
                    // Model & Reasoning Effort
                    .when(active_provider != AiProvider::NotebookLm, |col| col.child(
                        subtle_card(cx)
                            .child(
                                h_flex()
                                    .items_center()
                                    .justify_between()
                                    .gap_2()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_semibold()
                                            .text_color(cx.theme().foreground)
                                            .child(lang.pick("Model & Düşünme Eforu", "Model & Reasoning Effort")),
                                    )
                                    .when(can_refresh_models, |row| {
                                        let ws = ws.clone();
                                        let loading = modal_snapshot.models_loading;
                                        row.child(
                                            Button::new("ai-refresh-models-btn")
                                                .xsmall()
                                                .outline()
                                                .icon(LucideIcon::RefreshCw)
                                                .label(if loading {
                                                    lang.pick("Yükleniyor…", "Refreshing…")
                                                } else {
                                                    lang.pick("Modelleri Yenile", "Refresh Models")
                                                })
                                                .on_click(move |_, _, cx| {
                                                    let _ = ws.update(cx, |ws, cx| {
                                                        ws.app.trigger_refresh_cli_models();
                                                        cx.notify();
                                                    });
                                                }),
                                        )
                                    }),
                            )
                            .child(Input::new(&self.model_input).id("ai-model-input"))
                            .when(!suggested_models.is_empty(), |card| {
                                card.child(
                                    h_flex()
                                        .gap_1p5()
                                        .flex_wrap()
                                        .child({
                                            let ws = ws.clone();
                                            let input = self.model_input.clone();
                                            let active = modal_snapshot.model.trim().is_empty();
                                            Button::new("model-default-pill")
                                                .xsmall()
                                                .map(|b| if active { b.primary() } else { b.outline() })
                                                .label(lang.pick("(Varsayılan)", "(Default)"))
                                                .on_click(move |_, window, cx| {
                                                    input.update(cx, |s, cx| {
                                                        s.set_value("", window, cx);
                                                    });
                                                    let _ = ws.update(cx, |ws, cx| {
                                                        if let Some(Modal::AiSettings(m)) =
                                                            ws.app.modal.as_mut()
                                                        {
                                                            m.model.clear();
                                                            cx.notify();
                                                        }
                                                    });
                                                })
                                        })
                                        .children(suggested_models.iter().enumerate().map(
                                            |(i, preset)| {
                                                let active = modal_snapshot.model.trim() == preset;
                                                let ws = ws.clone();
                                                let input = self.model_input.clone();
                                                let preset_owned = preset.clone();
                                                Button::new(("model-preset", i))
                                                    .xsmall()
                                                    .map(|b| {
                                                        if active {
                                                            b.primary()
                                                        } else {
                                                            b.outline()
                                                        }
                                                    })
                                                    .label(preset.clone())
                                                    .on_click(move |_, window, cx| {
                                                        let val = preset_owned.clone();
                                                        input.update(cx, |s, cx| {
                                                            s.set_value(val.clone(), window, cx);
                                                        });
                                                        let _ = ws.update(cx, |ws, cx| {
                                                            if let Some(Modal::AiSettings(m)) =
                                                                ws.app.modal.as_mut()
                                                            {
                                                                m.model = val.clone();
                                                                cx.notify();
                                                            }
                                                        });
                                                    })
                                            },
                                        )),
                                )
                            })
                            .child(
                                h_flex()
                                    .gap_1p5()
                                    .flex_wrap()
                                    .child({
                                        let ws = ws.clone();
                                        Button::new("effort-default")
                                            .xsmall()
                                            .map(|b| {
                                                if active_effort.is_none() {
                                                    b.primary()
                                                } else {
                                                    b.outline()
                                                }
                                            })
                                            .label(lang.pick("Efor: Varsayılan", "Effort: Default"))
                                            .on_click(move |_, _, cx| {
                                                let _ = ws.update(cx, |ws, cx| {
                                                    if let Some(Modal::AiSettings(m)) =
                                                        ws.app.modal.as_mut()
                                                    {
                                                        m.effort_idx = 0;
                                                        cx.notify();
                                                    }
                                                });
                                            })
                                    })
                                    .children(AiEffort::ALL.iter().enumerate().map(|(i, &eff)| {
                                        let active = active_effort == Some(eff);
                                        let ws = ws.clone();
                                        Button::new(("effort-pill", i))
                                            .xsmall()
                                            .map(|b| if active { b.primary() } else { b.outline() })
                                            .label(eff.as_env_str())
                                            .on_click(move |_, _, cx| {
                                                let _ = ws.update(cx, |ws, cx| {
                                                    if let Some(Modal::AiSettings(m)) =
                                                        ws.app.modal.as_mut()
                                                    {
                                                        m.effort_idx = i + 1;
                                                        cx.notify();
                                                    }
                                                });
                                            })
                                    })),
                            ),
                    ))
                    // Translation Model & Effort
                    .when(active_provider != AiProvider::NotebookLm, |col| col.child(
                        subtle_card(cx)
                            .child(
                                div()
                                    .text_xs()
                                    .font_semibold()
                                    .text_color(cx.theme().foreground)
                                    .child(lang.pick("Çeviri Modeli & Eforu", "Translation Model & Effort")),
                            )
                            .child(
                                Input::new(&self.translate_model_input)
                                    .id("ai-translate-model-input"),
                            )
                            .when(!suggested_models.is_empty(), |card| {
                                card.child(
                                    h_flex()
                                        .gap_1p5()
                                        .flex_wrap()
                                        .child({
                                            let ws = ws.clone();
                                            let input = self.translate_model_input.clone();
                                            let active =
                                                modal_snapshot.translate_model.trim().is_empty();
                                            Button::new("translate-model-auto-pill")
                                                .xsmall()
                                                .map(|b| if active { b.primary() } else { b.outline() })
                                                .label(lang.pick(
                                                    "(Otomatik: hydrogen)",
                                                    "(Auto: hydrogen)",
                                                ))
                                                .on_click(move |_, window, cx| {
                                                    input.update(cx, |s, cx| {
                                                        s.set_value("", window, cx);
                                                    });
                                                    let _ = ws.update(cx, |ws, cx| {
                                                        if let Some(Modal::AiSettings(m)) =
                                                            ws.app.modal.as_mut()
                                                        {
                                                            m.translate_model.clear();
                                                            cx.notify();
                                                        }
                                                    });
                                                })
                                        })
                                        .children(suggested_models.iter().enumerate().map(
                                            |(i, preset)| {
                                                let active =
                                                    modal_snapshot.translate_model.trim() == preset;
                                                let ws = ws.clone();
                                                let input = self.translate_model_input.clone();
                                                let preset_owned = preset.clone();
                                                Button::new(("translate-model-preset", i))
                                                    .xsmall()
                                                    .map(|b| {
                                                        if active {
                                                            b.primary()
                                                        } else {
                                                            b.outline()
                                                        }
                                                    })
                                                    .label(preset.clone())
                                                    .on_click(move |_, window, cx| {
                                                        let val = preset_owned.clone();
                                                        input.update(cx, |s, cx| {
                                                            s.set_value(val.clone(), window, cx);
                                                        });
                                                        let _ = ws.update(cx, |ws, cx| {
                                                            if let Some(Modal::AiSettings(m)) =
                                                                ws.app.modal.as_mut()
                                                            {
                                                                m.translate_model = val.clone();
                                                                cx.notify();
                                                            }
                                                        });
                                                    })
                                            },
                                        )),
                                )
                            })
                            .child(
                                h_flex()
                                    .gap_1p5()
                                    .flex_wrap()
                                    .child({
                                        let ws = ws.clone();
                                        Button::new("translate-effort-auto")
                                            .xsmall()
                                            .map(|b| {
                                                if active_translate_effort.is_none() {
                                                    b.primary()
                                                } else {
                                                    b.outline()
                                                }
                                            })
                                            .label(lang.pick(
                                                "Efor: Otomatik (low)",
                                                "Effort: Auto (low)",
                                            ))
                                            .on_click(move |_, _, cx| {
                                                let _ = ws.update(cx, |ws, cx| {
                                                    if let Some(Modal::AiSettings(m)) =
                                                        ws.app.modal.as_mut()
                                                    {
                                                        m.translate_effort_idx = 0;
                                                        cx.notify();
                                                    }
                                                });
                                            })
                                    })
                                    .children(AiEffort::ALL.iter().enumerate().map(|(i, &eff)| {
                                        let active = active_translate_effort == Some(eff);
                                        let ws = ws.clone();
                                        Button::new(("translate-effort-pill", i))
                                            .xsmall()
                                            .map(|b| if active { b.primary() } else { b.outline() })
                                            .label(eff.as_env_str())
                                            .on_click(move |_, _, cx| {
                                                let _ = ws.update(cx, |ws, cx| {
                                                    if let Some(Modal::AiSettings(m)) =
                                                        ws.app.modal.as_mut()
                                                    {
                                                        m.translate_effort_idx = i + 1;
                                                        cx.notify();
                                                    }
                                                });
                                            })
                                    })),
                            ),
                    ))
                    // Endpoints & Masked API Keys
                    .when(active_provider != AiProvider::NotebookLm, |col| col.child(
                        subtle_card(cx)
                            .child(
                                div()
                                    .text_xs()
                                    .font_semibold()
                                    .text_color(cx.theme().foreground)
                                    .child(lang.pick("API Anahtarları & Uç Nokta", "API Keys & Endpoint")),
                            )
                            .child(
                                h_flex()
                                    .gap_2()
                                    .child(
                                        v_flex()
                                            .flex_1()
                                            .min_w_0()
                                            .gap_1()
                                            .child(div().text_xs().child("Gemini API Key"))
                                            .child(
                                                Input::new(&self.gemini_key_input)
                                                    .id("ai-gemini-key")
                                                    .mask_toggle(),
                                            ),
                                    )
                                    .child(
                                        v_flex()
                                            .flex_1()
                                            .min_w_0()
                                            .gap_1()
                                            .child(div().text_xs().child("OpenAI API Key"))
                                            .child(
                                                Input::new(&self.openai_key_input)
                                                    .id("ai-openai-key")
                                                    .mask_toggle(),
                                            ),
                                    ),
                            )
                            .child(
                                h_flex()
                                    .gap_2()
                                    .child(
                                        v_flex()
                                            .flex_1()
                                            .min_w_0()
                                            .gap_1()
                                            .child(div().text_xs().child("Base URL"))
                                            .child(Input::new(&self.base_url_input).id("ai-base-url")),
                                    )
                                    .child(
                                        v_flex()
                                            .w(px(120.))
                                            .flex_shrink_0()
                                            .gap_1()
                                            .child(div().text_xs().child(lang.pick("Zaman Aşımı (sn)", "Timeout (s)")))
                                            .child(Input::new(&self.timeout_input).id("ai-timeout")),
                                    ),
                            )
                            .child(
                                v_flex()
                                    .gap_1()
                                    .child(div().text_xs().child(lang.pick("Özel Komut (Custom)", "Custom Command")))
                                    .child(Input::new(&self.custom_cmd_input).id("ai-custom-cmd")),
                            ),
                    ))
                    // Live Connection Test Bar
                    .child(
                        h_flex()
                            .items_center()
                            .justify_between()
                            .gap_3()
                            .child(
                                Button::new("ai-test-conn-btn")
                                    .outline()
                                    .icon(LucideIcon::Zap)
                                    .label(lang.pick("Bağlantıyı Test Et", "Test Connection"))
                                    .on_click({
                                        let ws = ws.clone();
                                        move |_, _, cx| {
                                            let _ = ws.update(cx, |ws, cx| {
                                                if let Some(Modal::AiSettings(mut modal)) =
                                                    ws.app.modal.take()
                                                {
                                                    let _ = ws.app.trigger_ai_settings_test(
                                                        &mut modal,
                                                    );
                                                    ws.app.modal = Some(Modal::AiSettings(modal));
                                                    cx.notify();
                                                }
                                            });
                                        }
                                    }),
                            )
                            .when_some(modal_snapshot.test_result.clone(), |row, (ok, msg)| {
                                row.child(
                                    h_flex()
                                        .flex_1()
                                        .items_center()
                                        .gap_1p5()
                                        .child(
                                            Icon::new(if ok {
                                                LucideIcon::CircleCheck
                                            } else {
                                                LucideIcon::CircleX
                                            })
                                            .small()
                                            .text_color(if ok {
                                                cx.theme().success
                                            } else {
                                                cx.theme().danger
                                            }),
                                        )
                                        .child(
                                            div()
                                                .text_xs()
                                                .text_color(if ok {
                                                    cx.theme().success
                                                } else {
                                                    cx.theme().danger
                                                })
                                                .child(msg),
                                        ),
                                )
                            }),
                    ),
            )
            .into_any_element()
    }
}

pub fn open_with(
    weak: WeakEntity<StudiaWorkspace>,
    lang: Lang,
    initial: AiSettingsModal,
    window: &mut Window,
    cx: &mut gpui_kit::App,
) {
    let dialog_view = cx.new(|cx| AiSettingsDialog::new(weak.clone(), &initial, window, cx));
    let weak_ok = weak.clone();
    let weak_cancel = weak.clone();
    let weak_close = weak;

    window.open_dialog(cx, move |dialog, _, _| {
        let weak_ok = weak_ok.clone();
        let weak_cancel = weak_cancel.clone();
        let weak_close = weak_close.clone();
        dialog
            .title(lang.pick(
                "AI Sağlayıcı, Model & Ana Dil",
                "AI Provider, Model & Language",
            ))
            .width(px(680.))
            .child(dialog_view.clone())
            .footer(
                DialogFooter::new()
                    .child(DialogClose::new().trigger(|btn| btn.label(lang.pick("Kapat", "Close"))))
                    .child(
                        DialogAction::new().child(
                            Button::new("ai-settings-save-btn")
                                .primary()
                                .label(lang.pick("Kaydet (.env)", "Save (.env)")),
                        ),
                    ),
            )
            .on_ok(move |_, _, cx| AiSettingsDialog::try_save_ws(&weak_ok, cx))
            .on_cancel(move |_, _, cx| {
                let _ = weak_cancel.update(cx, |ws, cx| {
                    ws.app.close_modal();
                    cx.notify();
                });
                true
            })
            .on_close(move |_, _, cx| {
                let _ = weak_close.update(cx, |ws, cx| {
                    ws.app.close_modal();
                    cx.notify();
                });
            })
    });
}
