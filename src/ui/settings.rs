use super::*;
use gpui::component::{
    button::*,
    input::{Input, InputState, NumberInput},
    *,
};
pub(super) struct Editor {
    name: Entity<InputState>,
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
        let mut speed = |v: f64| {
            cx.new(|cx| {
                InputState::new(w, cx)
                    .default_value(format!("{v:.1}"))
                    .min(1.)
                    .max(6.)
                    .step(0.1)
            })
        };
        self.editor = Some(Editor {
            name,
            slow: speed(s.slow),
            fast: speed(s.fast),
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
            self.reset(0)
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
