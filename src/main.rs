extern crate gpui_kit as gpui;
mod bluetooth;
mod controller;
mod fitshow;
mod settings;
mod t3;
mod ui;
use gpui::*;

fn init_ui(cx: &mut App) {
    use gpui::component::{Theme, ThemeMode};

    gpui::init(cx);
    Theme::change(ThemeMode::Dark, None, cx);
    Theme::update(cx, |theme| {
        theme.background = rgb(0x0e141e).into();
        theme.muted = rgb(0x192331).into();
        theme.muted_foreground = rgb(0xa3b2c6).into();
        theme.secondary = rgb(0x293649).into();
        theme.primary = rgb(0x60efc1).into();
        theme.primary_hover = rgb(0x89ffda).into();
        theme.primary_active = rgb(0x3bcda2).into();
        theme.primary_foreground = theme.background;
        theme.ring = theme.primary;
    });
}

fn main() {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let _guard = runtime.enter();
    let mut args = std::env::args().skip(1);
    let demo = std::env::current_exe().is_ok_and(|p| p.ends_with("tr3admill-demo"))
        || match args.next().as_deref() {
            #[cfg(target_os = "macos")]
            Some("--bridge") => {
                let result =
                    runtime.block_on(bluetooth::macos::run(&args.next().unwrap_or_default()));
                if let Err(e) = result {
                    println!(
                        "state error {}",
                        e.to_string().lines().next().unwrap_or("Bluetooth")
                    );
                    std::process::exit(1)
                }
                // A blocking stdin reader may still be waiting after a disconnect.
                std::process::exit(0)
            }
            Some("--demo") => true,
            None => false,
            _ => {
                eprintln!("Usage: tr3admill [--demo]");
                return;
            }
        };
    gpui::application()
        .with_assets(gpui::assets::Assets)
        .run(move |cx| {
            init_ui(cx);
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit()
                }
            })
            .detach();
            let options = WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(Bounds::centered(
                    None,
                    size(px(396.), px(620.)),
                    cx,
                ))),
                window_min_size: Some(size(px(360.), px(560.))),
                titlebar: Some(TitlebarOptions {
                    title: Some("Tr3admill".into()),
                    ..Default::default()
                }),
                ..Default::default()
            };
            gpui::open_window(options, cx, move |_, cx| {
                cx.new(|cx| ui::Dashboard::new(demo, cx))
            })
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}
