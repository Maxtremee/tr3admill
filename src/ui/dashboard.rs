use super::{Dashboard, dial::dial};
use gpui::{
    component::{button::*, *},
    *,
};
fn logo(color: Hsla) -> impl IntoElement {
    canvas(
        |_, _, _| (),
        move |bounds, _, window, _| {
            for (x, y) in [(2., 14.), (9., 9.), (16., 4.)] {
                let from = bounds.origin + point(px(x), px(20.));
                let to = bounds.origin + point(px(x + 5.), px(y));
                let mut line = PathBuilder::stroke(px(4.));
                line.move_to(from);
                line.line_to(to);
                if let Ok(path) = line.build() {
                    window.paint_path(path, color)
                }
                for end in [from, to] {
                    window.paint_quad(
                        fill(
                            Bounds::new(end - point(px(2.), px(2.)), size(px(4.), px(4.))),
                            color,
                        )
                        .corner_radii(px(2.)),
                    );
                }
            }
        },
    )
    .size(px(24.))
    .flex_shrink_0()
}
impl Render for Dashboard {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let b = &self.belt;
        let moving = b.moving();
        let target = (!moving || b.fast.is_some()).then(|| b.target());
        let goal = target
            .map(|n| format!("{} {n:.1} km/h", if moving { "Target" } else { "Start at" }))
            .unwrap_or("No target".into());
        let muted = cx.theme().muted_foreground;
        let header = div()
            .h_flex()
            .w_full()
            .gap_2()
            .child(logo(cx.theme().primary))
            .child(
                div()
                    .text_xl()
                    .font_weight(FontWeight::BOLD)
                    .child("Tr3admill"),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_right()
                    .text_color(muted)
                    .child(b.settings.device.clone()),
            )
            .child(
                Button::new("settings")
                    .label("Settings")
                    .small()
                    .on_click(cx.listener(|app, _, w, cx| app.open_settings(w, cx))),
            );
        let content = {
            div()
                .v_flex()
                .items_center()
                .size_full()
                .gap_1()
                .child(dial(b.speed, target, cx))
                .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child(
                    if b.status == crate::bluetooth::session::SEARCHING {
                        shimmer::ShimmerText::new(b.status.clone())
                            .id("searching")
                            .into_any_element()
                    } else {
                        b.status.clone().into_any_element()
                    },
                ))
                .child(goal.clone())
                .child(div().text_color(muted).child(b.stats.clone()))
                .child(
                    div()
                        .mt_2()
                        .v_flex()
                        .w_full()
                        .flex_1()
                        .min_h_0()
                        .bg(cx.theme().muted)
                        .rounded_lg()
                        .p_3()
                        .gap_2()
                        .child(
                            div()
                                .font_weight(FontWeight::SEMIBOLD)
                                .child(self.headline.clone()),
                        )
                        .child(
                            div()
                                .debug_selector(|| "thread-list".into())
                                .id("threads")
                                .flex_1()
                                .min_h_0()
                                .overflow_y_scroll()
                                .children(
                                    self.details
                                        .iter()
                                        .map(|line| div().w_full().child(line.clone())),
                                ),
                        ),
                )
                .into_any_element()
        };
        let action = Button::new("action")
            .w_full()
            .h(px(58.))
            .large()
            .label(if moving { "Stop" } else { "Start" })
            .tooltip(if moving { b.status.clone() } else { goal })
            .disabled(!b.enabled())
            .on_click(cx.listener(|app, _, _, cx| {
                if app.store.is_none() {
                    let state = if app.belt.moving() { 4 } else { 3 };
                    app.belt.receive(&crate::fitshow::frame(&[
                        81,
                        state,
                        (app.belt.target() * 10.) as u8,
                        0,
                    ]))
                } else {
                    app.belt.action()
                }
                cx.notify();
            }));
        div()
            .v_flex()
            .size_full()
            .gap_3()
            .p_4()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(header)
            .child(div().flex_1().min_h_0().overflow_hidden().child(content))
            .children((!self.error.is_empty()).then(|| {
                div()
                    .max_h(px(48.))
                    .id("errors")
                    .overflow_y_scroll()
                    .text_color(cx.theme().danger)
                    .child(self.error.clone())
            }))
            .child(if moving {
                action.danger()
            } else {
                action.success()
            })
    }
}
