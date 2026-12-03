use crate::course::DayConfig;
use crate::gui::views::{soft_pill, subtle_card};
use crate::gui::workspace::StudiaWorkspace;
use crate::i18n::Lang;
use crate::modals::{Modal, PlanEditModal, PlanEditPrompt, TASK_CMD_KINDS};
use gpui_kit::assets::IconName as LucideIcon;
use gpui_kit::component::{
    ActiveTheme as _, Sizable as _, StyledExt as _, WindowExt as _,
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
    Render, StatefulInteractiveElement as _, Styled as _, Subscription, WeakEntity, Window, div,
    prelude::FluentBuilder as _, px,
};

pub struct PlanEditorDialog {
    workspace: WeakEntity<StudiaWorkspace>,
    day_title_input: Entity<InputState>,
    task_cmd_kind: usize,
    task_arg_input: Entity<InputState>,
    task_label_input: Entity<InputState>,
    editing_task_idx: Option<usize>,
    _subscriptions: Vec<Subscription>,
}

impl PlanEditorDialog {
    pub fn new(
        workspace: WeakEntity<StudiaWorkspace>,
        initial: &PlanEditModal,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let initial_day_title = initial
            .days
            .get(initial.day_idx)
            .map(|d| d.title.clone())
            .unwrap_or_default();

        let day_title_input = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value(initial_day_title)
                .placeholder("Day title")
        });
        let task_arg_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Topic / count (optional)"));
        let task_label_input =
            cx.new(|cx| InputState::new(window, cx).placeholder("Task label (auto if empty)"));

        let ws = workspace.clone();
        let day_title_clone = day_title_input.clone();
        let sub = cx.subscribe(&day_title_input, move |_, _, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change) {
                let title = day_title_clone.read(cx).value().to_string();
                let _ = ws.update(cx, |ws, cx| {
                    if let Some(Modal::PlanEdit(m)) = ws.app.modal.as_mut()
                        && let Some(day) = m.days.get_mut(m.day_idx)
                    {
                        day.title = title;
                        m.error = None;
                        cx.notify();
                    }
                });
            }
        });

        Self {
            workspace,
            day_title_input,
            task_cmd_kind: 1,
            task_arg_input,
            task_label_input,
            editing_task_idx: None,
            _subscriptions: vec![sub],
        }
    }

    fn sync_day_title(&self, window: &mut Window, cx: &mut Context<Self>) {
        let title = self
            .workspace
            .read_with(cx, |ws, _| {
                if let Some(Modal::PlanEdit(m)) = ws.app.modal.as_ref() {
                    m.days
                        .get(m.day_idx)
                        .map(|d| d.title.clone())
                        .unwrap_or_default()
                } else {
                    String::new()
                }
            })
            .unwrap_or_default();
        self.day_title_input.update(cx, |s, cx| {
            s.set_value(title, window, cx);
        });
    }

    fn load_task_into_form(
        &mut self,
        task_idx: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let found = self
            .workspace
            .read_with(cx, |ws, _| {
                if let Some(Modal::PlanEdit(m)) = ws.app.modal.as_ref()
                    && let Some(task) = m.days.get(m.day_idx).and_then(|d| d.tasks.get(task_idx))
                {
                    Some(PlanEditPrompt::from_task(task, false))
                } else {
                    None
                }
            })
            .ok()
            .flatten();
        if let Some(PlanEditPrompt::TaskForm {
            cmd_kind,
            arg,
            label,
            ..
        }) = found
        {
            self.task_cmd_kind = cmd_kind;
            self.editing_task_idx = Some(task_idx);
            self.task_arg_input
                .update(cx, |s, cx| s.set_value(arg, window, cx));
            self.task_label_input
                .update(cx, |s, cx| s.set_value(label, window, cx));
            cx.notify();
        }
    }

    fn save_task_from_form(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let arg = self.task_arg_input.read(cx).value().to_string();
        let label = self.task_label_input.read(cx).value().to_string();
        let cmd_kind = self.task_cmd_kind;
        let editing_idx = self.editing_task_idx.take();

        let _ = self.workspace.update(cx, |ws, cx| {
            let lang = ws.app.lang;
            let built = PlanEditPrompt::build_task(cmd_kind, &arg, &label, lang);
            if let Some(Modal::PlanEdit(m)) = ws.app.modal.as_mut()
                && let Some(day) = m.days.get_mut(m.day_idx)
            {
                if let Some(idx) = editing_idx.filter(|&i| i < day.tasks.len()) {
                    day.tasks[idx] = built;
                    m.task_idx = idx;
                } else {
                    day.tasks.push(built);
                    m.task_idx = day.tasks.len().saturating_sub(1);
                }
                m.error = None;
                cx.notify();
            }
        });
        self.task_arg_input
            .update(cx, |s, cx| s.set_value("", window, cx));
        self.task_label_input
            .update(cx, |s, cx| s.set_value("", window, cx));
        cx.notify();
    }

    pub fn try_save_ws(workspace: &WeakEntity<StudiaWorkspace>, cx: &mut gpui_kit::App) -> bool {
        let mut keep_open = false;
        let _ = workspace.update(cx, |ws, cx| {
            if let Some(Modal::PlanEdit(mut modal)) = ws.app.modal.take() {
                match ws.app.save_plan_edit(&mut modal) {
                    Ok(true) => {
                        ws.app.modal = Some(Modal::PlanEdit(modal));
                        keep_open = true;
                    }
                    Ok(false) => {
                        keep_open = false;
                    }
                    Err(err) => {
                        modal.error = Some(crate::config::redact_error(ws.app.root(), &err));
                        ws.app.modal = Some(Modal::PlanEdit(modal));
                        keep_open = true;
                    }
                }
                cx.notify();
            }
        });
        !keep_open
    }
}

fn cmd_kind_label(idx: usize, lang: Lang) -> &'static str {
    match idx {
        0 => lang.pick("Okuma", "Reading"),
        1 => lang.pick("Anlat (/anlat)", "Lesson"),
        2 => "Quiz",
        3 => lang.pick("Kart (/kelime)", "Cards"),
        4 => lang.pick("Tekrar", "Review"),
        5 => lang.pick("Deneme", "Exam"),
        _ => "",
    }
}

impl Render for PlanEditorDialog {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some((lang, modal)) = self
            .workspace
            .read_with(cx, |ws, _| {
                if let Some(Modal::PlanEdit(m)) = ws.app.modal.as_ref() {
                    Some((ws.app.lang, m.clone()))
                } else {
                    None
                }
            })
            .ok()
            .flatten()
        else {
            return div().into_any_element();
        };

        let day_idx = modal.day_idx.min(modal.days.len().saturating_sub(1));
        let tasks = modal
            .days
            .get(day_idx)
            .map(|d| d.tasks.clone())
            .unwrap_or_default();
        let ws = self.workspace.clone();

        v_flex()
            .gap_3()
            .when_some(modal.error.clone(), |col, err| {
                col.child(Alert::new("plan-edit-err", err).with_variant(AlertVariant::Error))
            })
            .child(
                h_flex()
                    .gap_4()
                    .h(px(380.))
                    .items_stretch()
                    // Left column: Days
                    .child(
                        subtle_card(cx)
                            .w(px(230.))
                            .h_full()
                            .child(
                                h_flex()
                                    .items_center()
                                    .justify_between()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_semibold()
                                            .text_color(cx.theme().foreground)
                                            .child(lang.pick("Günler", "Days")),
                                    )
                                    .child(
                                        Button::new("pe-add-day")
                                            .xsmall()
                                            .primary()
                                            .icon(LucideIcon::Plus)
                                            .label(lang.pick("Gün", "Day"))
                                            .on_click(cx.listener({
                                                let ws = ws.clone();
                                                move |this, _, window, cx| {
                                                    let _ = ws.update(cx, |ws, cx| {
                                                        if let Some(Modal::PlanEdit(m)) =
                                                            ws.app.modal.as_mut()
                                                        {
                                                            let next_num = m.days.len() + 1;
                                                            m.days.push(DayConfig {
                                                                day: next_num,
                                                                title: match ws.app.lang {
                                                                    Lang::Tr => {
                                                                        format!("Gün {next_num}")
                                                                    }
                                                                    Lang::En => {
                                                                        format!("Day {next_num}")
                                                                    }
                                                                },
                                                                tasks: Vec::new(),
                                                            });
                                                            m.day_idx = m.days.len() - 1;
                                                            m.renumber_days();
                                                            cx.notify();
                                                        }
                                                    });
                                                    this.editing_task_idx = None;
                                                    this.sync_day_title(window, cx);
                                                }
                                            })),
                                    ),
                            )
                            .child(
                                div()
                                    .id("pe-days-list")
                                    .flex_1()
                                    .min_h_0()
                                    .overflow_y_scrollbar()
                                    .child(v_flex().gap_1().children(
                                        modal.days.iter().enumerate().map(|(i, day)| {
                                            let active = i == day_idx;
                                            let can_del = modal.days.len() > 1;
                                            let ws_sel = ws.clone();
                                            let ws_del = ws.clone();
                                            h_flex()
                                                .id(("pe-day-row", i))
                                                .items_center()
                                                .justify_between()
                                                .px_2()
                                                .py_1p5()
                                                .rounded(cx.theme().radius)
                                                .bg(if active {
                                                    cx.theme().accent
                                                } else {
                                                    gpui_kit::transparent_black()
                                                })
                                                .cursor_pointer()
                                                .on_click(cx.listener(move |this, _, window, cx| {
                                                    let _ = ws_sel.update(cx, |ws, cx| {
                                                        if let Some(Modal::PlanEdit(m)) =
                                                            ws.app.modal.as_mut()
                                                        {
                                                            m.day_idx = i;
                                                            m.clamp_task();
                                                            cx.notify();
                                                        }
                                                    });
                                                    this.editing_task_idx = None;
                                                    this.sync_day_title(window, cx);
                                                }))
                                                .child(
                                                    div()
                                                        .flex_1()
                                                        .min_w_0()
                                                        .text_xs()
                                                        .truncate()
                                                        .text_color(cx.theme().foreground)
                                                        .child(format!("{}. {}", day.day, day.title)),
                                                )
                                                .when(can_del, |r| {
                                                    r.child(
                                                        Button::new(("pe-del-day", i))
                                                            .xsmall()
                                                            .ghost()
                                                            .icon(LucideIcon::Trash)
                                                            .on_click(cx.listener(
                                                                move |this, _, window, cx| {
                                                                    let _ = ws_del.update(cx, |ws, cx| {
                                                                        if let Some(Modal::PlanEdit(m)) =
                                                                            ws.app.modal.as_mut()
                                                                            && m.days.len() > 1
                                                                        {
                                                                            m.days.remove(i);
                                                                            m.renumber_days();
                                                                            cx.notify();
                                                                        }
                                                                    });
                                                                    this.editing_task_idx = None;
                                                                    this.sync_day_title(window, cx);
                                                                },
                                                            )),
                                                    )
                                                })
                                        }),
                                    )),
                            ),
                    )
                    // Right column: Selected day title + tasks + task composer
                    .child(
                        v_flex()
                            .flex_1()
                            .h_full()
                            .gap_3()
                            .child(
                                h_flex()
                                    .gap_2()
                                    .items_center()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_semibold()
                                            .text_color(cx.theme().muted_foreground)
                                            .child(lang.pick("Gün Başlığı:", "Day Title:")),
                                    )
                                    .child(
                                        div()
                                            .flex_1()
                                            .child(Input::new(&self.day_title_input).id("pe-day-title")),
                                    ),
                            )
                            .child(
                                subtle_card(cx)
                                    .flex_1()
                                    .min_h_0()
                                    .child(
                                        div()
                                            .text_xs()
                                            .font_semibold()
                                            .text_color(cx.theme().foreground)
                                            .child(lang.pick("Günün Görevleri", "Tasks for Day")),
                                    )
                                    .child(
                                        div()
                                            .id("pe-tasks-scroll")
                                            .flex_1()
                                            .min_h_0()
                                            .overflow_y_scrollbar()
                                            .child(
                                                v_flex()
                                                    .gap_1p5()
                                                    .when(tasks.is_empty(), |c| {
                                                        c.child(
                                                            div()
                                                                .text_xs()
                                                                .text_color(cx.theme().muted_foreground)
                                                                .child(lang.pick(
                                                                    "Bu günde görev yok. Aşağıdan ekleyebilirsin.",
                                                                    "No tasks yet. Add one below.",
                                                                )),
                                                        )
                                                    })
                                                    .children(tasks.into_iter().enumerate().map(
                                                        |(t_idx, task)| {
                                                            let ws_del = ws.clone();
                                                            h_flex()
                                                                .id(("pe-task-row", t_idx))
                                                                .items_center()
                                                                .justify_between()
                                                                .gap_2()
                                                                .px_2()
                                                                .py_1()
                                                                .rounded(cx.theme().radius)
                                                                .border_1()
                                                                .border_color(cx.theme().border)
                                                                .child(
                                                                    h_flex()
                                                                        .flex_1()
                                                                        .gap_2()
                                                                        .items_center()
                                                                        .min_w_0()
                                                                        .overflow_hidden()
                                                                        .when(!task.command.is_empty(), |r| {
                                                                            r.child(soft_pill(
                                                                                task.command.clone(),
                                                                                cx.theme().primary,
                                                                                cx,
                                                                            ))
                                                                        })
                                                                        .child(
                                                                            div()
                                                                                .flex_1()
                                                                                .min_w_0()
                                                                                .text_xs()
                                                                                .text_color(cx.theme().foreground)
                                                                                .truncate()
                                                                                .child(task.label),
                                                                        ),
                                                                )
                                                                .child(
                                                                    h_flex()
                                                                        .flex_shrink_0()
                                                                        .gap_1()
                                                                        .child(
                                                                            Button::new(("pe-task-edit", t_idx))
                                                                                .xsmall()
                                                                                .ghost()
                                                                                .label(lang.pick("Düzenle", "Edit"))
                                                                                .on_click(cx.listener(move |this, _, window, cx| {
                                                                                    this.load_task_into_form(t_idx, window, cx);
                                                                                })),
                                                                        )
                                                                        .child(
                                                                            Button::new(("pe-task-del", t_idx))
                                                                                .xsmall()
                                                                                .ghost()
                                                                                .icon(LucideIcon::Trash)
                                                                                .on_click(move |_, _, cx| {
                                                                                    let _ = ws_del.update(cx, |ws, cx| {
                                                                                        if let Some(Modal::PlanEdit(m)) =
                                                                                            ws.app.modal.as_mut()
                                                                                            && let Some(day) = m.days.get_mut(m.day_idx)
                                                                                            && t_idx < day.tasks.len()
                                                                                        {
                                                                                            day.tasks.remove(t_idx);
                                                                                            m.clamp_task();
                                                                                            cx.notify();
                                                                                        }
                                                                                    });
                                                                                }),
                                                                        ),
                                                                )
                                                        },
                                                    )),
                                            ),
                                    ),
                            )
                            // Task Form
                            .child(
                                subtle_card(cx)
                                    .child(
                                        h_flex().gap_1().flex_wrap().children(
                                            (0..TASK_CMD_KINDS.len()).map(|kind_idx| {
                                                let active = self.task_cmd_kind == kind_idx;
                                                Button::new(("pe-cmd-kind", kind_idx))
                                                    .xsmall()
                                                    .map(|b| if active { b.primary() } else { b.outline() })
                                                    .label(cmd_kind_label(kind_idx, lang))
                                                    .on_click(cx.listener(move |this, _, _, cx| {
                                                        this.task_cmd_kind = kind_idx;
                                                        cx.notify();
                                                    }))
                                            }),
                                        ),
                                    )
                                    .child(
                                        h_flex()
                                            .gap_2()
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .child(Input::new(&self.task_arg_input).id("pe-task-arg")),
                                            )
                                            .child(
                                                div()
                                                    .flex_1()
                                                    .min_w_0()
                                                    .child(Input::new(&self.task_label_input).id("pe-task-label")),
                                            )
                                            .child(
                                                Button::new("pe-task-save")
                                                    .small()
                                                    .flex_shrink_0()
                                                    .primary()
                                                    .icon(if self.editing_task_idx.is_some() {
                                                        LucideIcon::Check
                                                    } else {
                                                        LucideIcon::Plus
                                                    })
                                                    .label(if self.editing_task_idx.is_some() {
                                                        lang.pick("Güncelle", "Update")
                                                    } else {
                                                        lang.pick("Ekle", "Add")
                                                    })
                                                    .on_click(cx.listener(|this, _, window, cx| {
                                                        this.save_task_from_form(window, cx);
                                                    })),
                                            ),
                                    ),
                            ),
                    ),
            )
            .into_any_element()
    }
}

pub fn open_with(
    weak: WeakEntity<StudiaWorkspace>,
    lang: Lang,
    initial: PlanEditModal,
    window: &mut Window,
    cx: &mut gpui_kit::App,
) {
    let dialog_view = cx.new(|cx| PlanEditorDialog::new(weak.clone(), &initial, window, cx));
    let weak_ok = weak.clone();
    let weak_cancel = weak.clone();
    let weak_close = weak;

    window.open_dialog(cx, move |dialog, _, _| {
        let weak_ok = weak_ok.clone();
        let weak_cancel = weak_cancel.clone();
        let weak_close = weak_close.clone();
        dialog
            .title(lang.pick("Çalışma Planı Düzenleyici", "Study Plan Editor"))
            .width(px(820.))
            .child(dialog_view.clone())
            .footer(
                DialogFooter::new()
                    .child(DialogClose::new().trigger(|btn| btn.label(lang.pick("Kapat", "Close"))))
                    .child(
                        DialogAction::new().child(
                            Button::new("plan-editor-save-btn")
                                .primary()
                                .label(lang.pick("Kaydet (course.json)", "Save (course.json)")),
                        ),
                    ),
            )
            .on_ok(move |_, _, cx| PlanEditorDialog::try_save_ws(&weak_ok, cx))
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
