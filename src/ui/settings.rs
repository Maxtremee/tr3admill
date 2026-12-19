use super::*;
use gpui::component::{
    button::*,
    input::{Input, InputEvent, InputState, NumberInput},
    *,
};
pub(super) struct Editor {
    name: Entity<InputState>,
    _bounds: Vec<Subscription>,
    slow: Entity<InputState>,
    fast: Entity<InputState>,
}
impl Dashboard {
    pub(super) fn open_settings(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let s = &self.belt.settings;
        let name = cx.new(|cx| {
            InputState::new(w, cx)
                .default_value(s.device.clone())
                .placeholder("Treadmill name")
        });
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
        self.editor = Some(Editor {
            name,
            slow,
            fast,
            _bounds: bounds,
        });
        cx.notify()
    }
    fn close(&mut self, cx: &mut Context<Self>) {
        self.scanner = None;
        self.editor = None;
        self.error.clear();
        cx.notify()
    }
    fn save(&mut self, cx: &mut Context<Self>) -> anyhow::Result<()> {
        let edit = self.editor.as_ref().unwrap();
        let speed = |field: &Entity<InputState>| -> anyhow::Result<f64> {
            let n = field.read(cx).value().trim().parse::<f64>()?;
            anyhow::ensure!(n.is_finite(), "Invalid speed");
            Ok((n.clamp(1., 6.) * 10.).round() / 10.)
        };
        let s = Settings {
            version: 1,
            device: edit.name.read(cx).value().trim().to_string(),
            slow: speed(&edit.slow)?,
            fast: speed(&edit.fast)?,
        };
        anyhow::ensure!(s.slow <= s.fast, "Slow speed cannot exceed fast speed");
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
        self.close(cx);
        Ok(())
    }
    pub(super) fn form(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let e = self.editor.as_ref().unwrap();
        let locked = self.belt.moving();
        let scanning = self.scanner.is_some();
        div()
            .v_flex()
            .size_full()
            .gap_2()
            .child(div().text_lg().child("Treadmill"))
            .child(
                div()
                    .h_flex()
                    .gap_2()
                    .child(
                        div().flex_1().min_w_0().child(
                            Input::new(&e.name)
                                .disabled(locked)
                                .accessibility_id("Treadmill name"),
                        ),
                    )
                    .child(
                        Button::new("scan")
                            .label(if scanning { "Scanning…" } else { "Scan" })
                            .disabled(locked || scanning)
                            .on_click(cx.listener(|app, _, _, cx| {
                                app.error.clear();
                                if app.store.is_some() {
                                    app.scanner = Some(Link::start(String::new()))
                                } else {
                                    app.seen.insert("FS-Demo".into());
                                }
                                cx.notify()
                            })),
                    ),
            )
            .child(
                div()
                    .id("devices")
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .children(self.seen.iter().enumerate().map(|(i, name)| {
                        let name = name.clone();
                        div().child(
                            Button::new(("device", i))
                                .ghost()
                                .label(name.clone())
                                .disabled(locked)
                                .on_click(cx.listener(move |app, _, w, cx| {
                                    app.editor.as_ref().unwrap().name.update(cx, |field, cx| {
                                        field.set_value(name.clone(), w, cx)
                                    })
                                })),
                        )
                    })),
            )
            .child("Slow speed · km/h")
            .child(NumberInput::new(&e.slow).accessibility_label("Slow speed in km/h"))
            .child("Fast speed · km/h")
            .child(NumberInput::new(&e.fast).accessibility_label("Fast speed in km/h"))
            .child(
                div()
                    .h_flex()
                    .gap_2()
                    .justify_end()
                    .child(
                        Button::new("cancel")
                            .label("Cancel")
                            .on_click(cx.listener(|app, _, _, cx| app.close(cx))),
                    )
                    .child(
                        Button::new("save")
                            .primary()
                            .label("Save")
                            .on_click(cx.listener(|app, _, _, cx| {
                                if let Err(e) = app.save(cx) {
                                    app.error = e.to_string();
                                    cx.notify()
                                }
                            })),
                    ),
            )
            .child(div().truncate().child(self.belt.status.clone()))
    }
}

#[cfg(test)]
mod tests {
    use super::Dashboard;
    use gpui::TestAppContext;
    #[gpui::test]
    fn settings_and_thread_layout(cx: &mut TestAppContext) {
        cx.update(gpui::init);
        let (view, cx) = cx.add_window_view(|_, cx| Dashboard::new(true, cx));
        cx.update(|window, cx| window.draw(cx).clear(cx));
        let before = cx.debug_bounds("thread-list").unwrap();
        view.update(cx, |app, cx| {
            app.details = vec!["Long title ".repeat(50); 20];
            cx.notify();
        });
        cx.update(|window, cx| window.draw(cx).clear(cx));
        assert_eq!(cx.debug_bounds("thread-list").unwrap(), before);
        cx.update(|window, cx| {
            view.update(cx, |app, cx| {
                app.belt.receive(&crate::fitshow::frame(&[81, 4]));
                app.open_settings(window, cx);
                let e = app.editor.as_ref().unwrap();
                e.name
                    .update(cx, |field, cx| field.set_value("FS-Typed", window, cx));
                app.seen.insert("FS-Other".into());
                assert_eq!(e.name.read(cx).value().as_ref(), "FS-Typed");
                app.close(cx);
                assert_eq!(app.belt.settings.device, "FS-Demo");
                app.open_settings(window, cx);
                app.editor
                    .as_ref()
                    .unwrap()
                    .fast
                    .update(cx, |field, cx| field.set_value("4.8", window, cx));
                app.save(cx).unwrap();
                assert_eq!(app.belt.target(), 4.8);
            })
        });
    }
}
