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
            gpui::open_window(options, cx, move |window, cx| {
                cx.new(|cx| ui::Dashboard::new(demo, window, cx))
            })
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}
