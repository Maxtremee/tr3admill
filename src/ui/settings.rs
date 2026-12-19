use super::*;
use gpui::component::{
    button::*,
    combobox::{Combobox, ComboboxState},
    input::{Input, InputEvent, InputState, NumberInput},
    searchable_list::SearchableVec,
    *,
};

struct Editor {
    parent: WeakEntity<Dashboard>,
    devices: Entity<ComboboxState<SearchableVec<String>>>,
    seen_count: usize,
    manual: bool,
    name: Entity<InputState>,
    slow: Entity<InputState>,
    fast: Entity<InputState>,
    error: String,
    _bounds: Vec<Subscription>,
}
impl Dashboard {
    pub(super) fn open_settings(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        if let Some(handle) = self.editor
            && handle.update(cx, |_, w, _| w.activate_window()).is_ok()
        {
            return;
        }
        let parent = cx.entity();
        let size = size(px(410.), px(330.));
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, size, cx))),
            window_min_size: Some(size),
            titlebar: Some(TitlebarOptions {
                title: Some("Tr3admill Settings".into()),
                ..Default::default()
            }),
            ..Default::default()
        };
        cx.spawn(async move |_, cx| {
            let task = cx.update(|cx| {
                gpui::open_window(options, cx, move |w, cx| {
                    cx.new(|cx| Editor::new(parent, w, cx))
                })
            });
            task.await.map(|_| ())
        })
        .detach_and_log_err(cx);
    }
    fn device_list(&self) -> SearchableVec<String> {
        let mut names = self.seen.clone();
        if !self.belt.settings.device.is_empty() {
            names.insert(self.belt.settings.device.clone());
        }
        SearchableVec::new(names.into_iter().collect::<Vec<_>>())
    }
    fn save(&mut self, s: Settings, cx: &mut Context<Self>) -> anyhow::Result<()> {
        let switch = s.device != self.belt.settings.device;
        anyhow::ensure!(
            !switch || !self.belt.moving(),
            "Stop the belt before switching treadmill"
        );
        if let Some(store) = &self.store {
            store.save(&s)?
        }
        self.belt.configure(s);
        if switch && self.store.is_some() {
            self.session.switch(&mut self.belt)
        }
        self.error.clear();
        cx.notify();
        Ok(())
    }
}
impl Editor {
    fn new(parent: Entity<Dashboard>, w: &mut Window, cx: &mut Context<Self>) -> Self {
        parent.update(cx, |app, _| app.editor = Some(w.window_handle()));
        let app = parent.read(cx);
        let seen_count = app.seen.len();
        let s = app.belt.settings.clone();
        let list = app.device_list();
        let devices = cx.new(|cx| ComboboxState::new(list, vec![], w, cx).searchable(true));
        devices.update(cx, |state, cx| {
            state.set_selected_values(std::slice::from_ref(&s.device), w, cx)
        });
        let name = cx.new(|cx| {
            InputState::new(w, cx)
                .default_value(s.device.clone())
                .placeholder("Treadmill name")
        });
        cx.observe_in(&parent, w, |editor, app, w, cx| {
            let app = app.read(cx);
            if editor.seen_count != app.seen.len() {
                editor.seen_count = app.seen.len();
                let list = app.device_list();
                editor
                    .devices
                    .update(cx, |state, cx| state.set_items(list, w, cx));
            }
            cx.notify()
        })
        .detach();
        cx.observe_release_in(&parent, w, |_, _, w, _| w.remove_window())
            .detach();
        cx.on_release(|editor, cx| {
            let _ = editor.parent.update(cx, |app, cx| {
                app.scanner = None;
                app.scan_error.clear();
                app.editor = None;
                cx.notify();
            });
        })
        .detach();
        let mut speed = |v: f64, min: f64, max: f64| {
            cx.new(|cx| {
                InputState::new(w, cx)
                    .default_value(format!("{v:.1}"))
                    .min(min)
                    .max(max)
                    .step(0.1)
            })
        };
        let slow = speed(s.slow, 1., s.fast);
        let fast = speed(s.fast, s.slow, 6.);
        let mut bounds = Vec::new();
        for (source, other, is_slow) in [(&slow, fast.clone(), true), (&fast, slow.clone(), false)]
        {
            bounds.push(
                cx.subscribe_in(source, w, move |_, field, event: &InputEvent, w, cx| {
                    if matches!(event, InputEvent::Change)
                        && let Ok(n) = field.read(cx).value().parse::<f64>()
                        && (1.0..=6.0).contains(&n)
                    {
                        other.update(cx, |input, cx| {
                            if is_slow {
                                input.set_min(Some(n), w, cx)
                            } else {
                                input.set_max(Some(n), w, cx)
                            }
                        });
                    }
                }),
            );
        }

        Self {
            parent: parent.downgrade(),
            devices,
            seen_count,
            manual: false,
            name,
            slow,
            fast,
            error: String::new(),
            _bounds: bounds,
        }
    }
    fn device(&self, cx: &App) -> String {
        if self.manual {
            self.name.read(cx).value().trim().to_owned()
        } else {
            self.devices.read(cx).selected_value().unwrap_or_default()
        }
    }
    fn save(&self, cx: &mut Context<Self>) -> anyhow::Result<()> {
        let speed = |field: &Entity<InputState>| -> anyhow::Result<f64> {
            let n = field.read(cx).value().trim().parse::<f64>()?;
            anyhow::ensure!(n.is_finite(), "Invalid speed");
            Ok((n.clamp(1., 6.) * 10.).round() / 10.)
        };
        let s = Settings {
            version: 1,
            device: self.device(cx),
            slow: speed(&self.slow)?,
            fast: speed(&self.fast)?,
        };
        anyhow::ensure!(s.slow <= s.fast, "Slow speed cannot exceed fast speed");

        self.parent.update(cx, |app, cx| app.save(s, cx))?
    }
}
impl Render for Editor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(parent) = self.parent.upgrade() else {
            return div();
        };
        let app = parent.read(cx);
        let locked = app.belt.moving();
        let scanning = app.scanner.is_some();
        let error = if self.error.is_empty() {
            &app.scan_error
        } else {
            &self.error
        };
        let device = if self.manual {
            Input::new(&self.name)
                .disabled(locked)
                .accessibility_id("Treadmill name")
                .into_any_element()
        } else {
            Combobox::new(&self.devices)
                .placeholder("Choose a treadmill")
                .search_placeholder("Filter devices")
                .cleanable(true)
                .disabled(locked)
                .menu_max_h(px(150.))
                .into_any_element()
        };
        div()
            .v_flex()
            .size_full()
            .p_5()
            .gap_3()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(
                div()
                    .h_flex()
                    .justify_between()
                    .child("Bluetooth treadmill")
                    .child(
                        Button::new("manual")
                            .small()
                            .ghost()
                            .label(if self.manual {
                                "Choose from list"
                            } else {
                                "Enter manually"
                            })
                            .disabled(locked)
                            .on_click(cx.listener(|editor, _, w, cx| {
                                if !editor.manual {
                                    let value = editor.device(cx);
                                    editor
                                        .name
                                        .update(cx, |input, cx| input.set_value(value, w, cx));
                                }
                                editor.manual = !editor.manual;
                                cx.notify()
                            })),
                    ),
            )
            .child(
                div()
                    .h_flex()
                    .gap_2()
                    .child(div().flex_1().min_w_0().child(device))
                    .child(
                        Button::new("scan")
                            .label(if scanning { "Scanning…" } else { "Scan" })
                            .disabled(scanning || locked)
                            .on_click(cx.listener(|editor, _, _, cx| {
                                editor.error.clear();
                                let _ = editor.parent.update(cx, |app, cx| {
                                    app.scan_error.clear();
                                    if app.store.is_some() {
                                        app.scanner = Some(Link::start(String::new()))
                                    } else {
                                        app.seen.insert("FS-Demo".into());
                                    }
                                    cx.notify()
                                });
                            })),
                    ),
            )
            .child(div().h_flex().gap_3().children(
                [("Slow", &self.slow), ("Fast", &self.fast)].map(|(label, input)| {
                    div()
                        .v_flex()
                        .gap_2()
                        .flex_1()
                        .min_w_0()
                        .child(format!("{label} · km/h"))
                        .child(
                            NumberInput::new(input)
                                .w_full()
                                .h(px(36.))
                                .accessibility_label(format!("{label} speed in km/h")),
                        )
                }),
            ))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .id("message")
                    .overflow_y_scroll()
                    .text_sm()
                    .text_color(if error.is_empty() {
                        cx.theme().muted_foreground
                    } else {
                        cx.theme().danger
                    })
                    .child(if !error.is_empty() {
                        error.clone()
                    } else if locked {
                        "Stop the belt to change the treadmill.".into()
                    } else {
                        "Speed range 1.0–6.0 km/h".into()
                    }),
            )
            .child(
                div()
                    .h_flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("cancel")
                            .label("Cancel")
                            .on_click(|_, w, _| w.remove_window()),
                    )
                    .child(
                        Button::new("save")
                            .primary()
                            .label("Save")
                            .on_click(cx.listener(|editor, _, w, cx| match editor.save(cx) {
                                Ok(()) => w.remove_window(),
                                Err(e) => {
                                    editor.error = e.to_string();
                                    cx.notify()
                                }
                            })),
                    ),
            )
    }
}
#[cfg(test)]
mod tests {
    use super::Dashboard;
    use gpui::TestAppContext;
    #[gpui::test]
    fn settings_and_thread_layout(cx: &mut TestAppContext) {
        cx.update(crate::init_ui);
        let (view, cx) = cx.add_window_view(|window, cx| Dashboard::new(true, window, cx));
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let before = cx.debug_bounds("thread-list").unwrap();
        view.update(cx, |app, cx| {
            app.belt.status = crate::bluetooth::session::SEARCHING.into();
            app.set_rows(vec!["Long title ".repeat(50); 20], cx);
            cx.notify();
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(cx.debug_bounds("thread-list").unwrap(), before);

        view.update(cx, |app, cx| {
            app.belt.receive(&crate::fitshow::frame(&[81, 4]));
            cx.notify()
        });
        cx.update(|w, cx| {
            use gpui::AppContext;
            let edit = cx.new(|cx| super::Editor::new(view.clone(), w, cx));
            edit.update(cx, |e, cx| {
                assert_eq!(e.device(cx), "FS-Demo");
                e.manual = true;
                e.name
                    .update(cx, |field, cx| field.set_value("FS-Typed", w, cx));
            });
            view.update(cx, |app, cx| {
                app.seen.insert("FS-Other".into());
                cx.notify()
            });
            assert_eq!(edit.read(cx).device(cx), "FS-Typed");
        });
        assert_eq!(
            view.read_with(cx, |app, _| app.belt.settings.device.clone()),
            "FS-Demo"
        );
        cx.update(|w, cx| {
            use gpui::AppContext;
            let edit = cx.new(|cx| super::Editor::new(view.clone(), w, cx));
            edit.update(cx, |e, cx| {
                e.fast.update(cx, |field, cx| field.set_value("4.8", w, cx));
                e.save(cx).unwrap();
            });
        });
        assert_eq!(view.read_with(cx, |app, _| app.belt.target()), 4.8);
    }
}
