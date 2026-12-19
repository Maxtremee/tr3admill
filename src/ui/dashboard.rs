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
const WIDE_AT: f32 = 680.;
const CONTROLS_WIDTH: f32 = 340.;

impl Render for Dashboard {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let wide = window.viewport_size().width >= px(WIDE_AT);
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
        let meter = div()
            .debug_selector(|| "meter".into())
            .v_flex()
            .items_center()
            .justify_center()
            .w_full()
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
            .child(div().text_color(muted).child(b.stats.clone()));
        let threads = div()
            .debug_selector(|| "thread-panel".into())
            .v_flex()
            .flex_1()
            .min_w_0()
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
                    .flex_1()
                    .min_h_0()
                    .child(list::List::new(&self.thread_list)),
            );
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
        let footer = div()
            .debug_selector(|| "belt-controls".into())
            .v_flex()
            .w_full()
            .flex_shrink_0()
            .gap_2()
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
            });
        let body = div().flex_1().min_h_0().gap_3();
        let body = if wide {
            body.flex()
                .flex_row()
                .gap_4()
                .child(
                    div()
                        .v_flex()
                        .flex_shrink_0()
                        .w(px(CONTROLS_WIDTH))
                        .gap_3()
                        .child(
                            div()
                                .v_flex()
                                .flex_1()
                                .min_h_0()
                                .justify_center()
                                .child(meter),
                        )
                        .child(footer),
                )
                .child(threads)
        } else {
            body.v_flex().child(meter).child(threads).child(footer)
        };
        div()
            .v_flex()
            .size_full()
            .gap_3()
            .p_4()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .child(header)
            .child(body)
    }
}

#[cfg(test)]
mod tests {
    use super::{CONTROLS_WIDTH, Dashboard};
    use gpui::{TestAppContext, px, size};

    #[gpui::test]
    fn dashboard_reflows_on_resize(cx: &mut TestAppContext) {
        cx.update(crate::init_ui);
        let (_, cx) = cx.add_window_view(|window, cx| Dashboard::new(true, window, cx));
        let mut layout = |width| {
            cx.simulate_resize(size(px(width), px(620.)));
            cx.run_until_parked();
            cx.update(|window, cx| window.draw(cx).clear(cx));
            ["meter", "thread-panel", "belt-controls"].map(|id| cx.debug_bounds(id).unwrap())
        };
        let [meter, threads, controls] = layout(396.);
        assert!(meter.bottom() <= threads.top());
        assert!(threads.bottom() <= controls.top());
        assert!(threads.size.height > px(0.));
        let [meter, threads, controls] = layout(760.);
        assert_eq!(meter.size.width, px(CONTROLS_WIDTH));
        assert_eq!(controls.size.width, meter.size.width);
        assert!(meter.right() <= threads.left());
        assert_eq!(controls.bottom(), threads.bottom());
        let [larger_meter, larger_threads, larger_controls] = layout(1100.);
        assert_eq!(larger_meter, meter);
        assert_eq!(larger_controls, controls);
        assert!(larger_threads.size.width > threads.size.width);
        let [_, threads, controls] = layout(360.);
        assert!(threads.bottom() <= controls.top());
    }
}
