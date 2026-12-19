use gpui::component::*;
use gpui::*;
pub fn dial(speed: Option<f64>, target: Option<f64>, cx: &App) -> impl IntoElement {
    let track = cx.theme().secondary;
    let active = cx.theme().primary;
    let marker = cx.theme().foreground;
    div()
        .relative()
        .size(px(224.))
        .flex_shrink_0()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .child(
            canvas(
                |_, _, _| (),
                move |bounds, _, window, _| {
                    let center = bounds.center();
                    let at = |value: f64, r: f32| {
                        let angle = (135. + 270. * value.clamp(0., 6.) / 6.).to_radians() as f32;
                        center + point(px(angle.cos() * r), px(angle.sin() * r))
                    };
                    for (value, color) in [(6., track), (speed.unwrap_or_default(), active)] {
                        if value <= 0. {
                            continue;
                        }
                        let mut path = PathBuilder::stroke(px(12.));
                        path.move_to(at(0., 100.));
                        for i in 1..=120 {
                            path.line_to(at(value * i as f64 / 120., 100.))
                        }
                        if let Ok(p) = path.build() {
                            window.paint_path(p, color)
                        }
                    }
                    if let Some(t) = target {
                        let mut path = PathBuilder::stroke(px(3.));
                        path.move_to(at(t, 87.));
                        path.line_to(at(t, 111.));
                        if let Ok(p) = path.build() {
                            window.paint_path(p, marker)
                        }
                    }
                },
            )
            .absolute()
            .size_full(),
        )
        .child(
            div()
                .text_size(px(54.))
                .font_weight(FontWeight::BOLD)
                .child(speed.map(|n| format!("{n:.1}")).unwrap_or("—".into())),
        )
        .child("km/h")
}
