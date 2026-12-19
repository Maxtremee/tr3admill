mod dashboard;
mod dial;
mod settings;
mod threads;
use crate::{
    bluetooth::{Event, Link, session::Session},
    controller::Controller,
    settings::{Settings, Store},
    t3,
};
use gpui::component::list::ListState;
use gpui::*;
use std::{
    collections::BTreeSet,
    time::{Duration, Instant},
};
use threads::ThreadRows;
use tokio::sync::mpsc;

pub struct Dashboard {
    belt: Controller,
    store: Option<Store>,
    editor: Option<AnyWindowHandle>,
    seen: BTreeSet<String>,
    session: Session,
    scanner: Option<Link>,
    scan_error: String,
    threads: mpsc::UnboundedReceiver<anyhow::Result<t3::Summary>>,
    headline: String,
    thread_list: Entity<ListState<ThreadRows>>,
    error: String,
}
impl Dashboard {
    pub fn new(demo: bool, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let home = std::env::home_dir().expect("No home directory");
        let store = (!demo).then(|| Store::new(&home));
        let mut error = String::new();
        let settings = store
            .as_ref()
            .map(|s| {
                s.load().unwrap_or_else(|e| {
                    error = format!("Settings: {e}");
                    Settings::default()
                })
            })
            .unwrap_or_default();
        let (tx, threads) = mpsc::unbounded_channel();
        let mut belt = Controller::default();
        belt.configure(settings);
        belt.status = "Choose your treadmill in Settings".into();
        if demo {
            belt.settings.device = "FS-Demo".into();
            belt.set_target(true);
            belt.receive(&crate::fitshow::frame(&[
                81, 3, 42, 0, 0, 0, 210, 4, 123, 2,
            ]));
        } else {
            tokio::spawn(async move {
                let mut interval = tokio::time::interval(Duration::from_secs(5));
                interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
                loop {
                    interval.tick().await;
                    if tx.send(t3::fetch(&home).await).is_err() {
                        break;
                    }
                }
            });
            cx.spawn(async move |this, cx| {
                loop {
                    tokio::time::sleep(Duration::from_millis(50)).await;
                    if this
                        .update(cx, |app, cx| {
                            if app.pump(cx) {
                                cx.notify()
                            }
                        })
                        .is_err()
                    {
                        break;
                    }
                }
            })
            .detach();
        }
        Self {
            store,
            belt,
            error,
            threads,
            headline: if demo {
                "All threads running".into()
            } else {
                "Checking T3 Code…".into()
            },
            thread_list: cx.new(|cx| {
                let rows = if demo {
                    vec!["3 active threads".into()]
                } else {
                    vec![]
                };
                ListState::new(ThreadRows(rows), window, cx).selectable(false)
            }),
            seen: BTreeSet::new(),
            session: Session::new(),
            scanner: None,
            scan_error: String::new(),
            editor: None,
        }
    }
    fn set_rows(&mut self, rows: Vec<String>, cx: &mut Context<Self>) {
        self.thread_list.update(cx, |list, cx| {
            let current = &mut list.delegate_mut().0;
            if *current != rows {
                *current = rows;
                cx.notify();
            }
        });
    }
    fn pump(&mut self, cx: &mut Context<Self>) -> bool {
        let now = Instant::now();
        let mut dirty = false;
        while let Ok(result) = self.threads.try_recv() {
            dirty = true;
            let (headline, rows) = match result {
                Err(e) => ("Thread status unavailable".into(), vec![e.to_string()]),
                Ok(s) => {
                    self.belt.set_target(s.fast());
                    let n = s.running;
                    if !s.fast() {
                        (
                            format!("{} waiting for you · {n} running", s.attention.len()),
                            s.attention,
                        )
                    } else if n == 0 {
                        (
                            "Nothing needs you".into(),
                            vec!["No active threads.".into()],
                        )
                    } else {
                        (
                            "All threads running".into(),
                            vec![format!(
                                "{n} active thread{}",
                                if n == 1 { "" } else { "s" }
                            )],
                        )
                    }
                }
            };
            self.headline = headline;
            self.set_rows(rows, cx);
        }
        while let Some(event) = self.scanner.as_mut().and_then(|l| l.events.try_recv().ok()) {
            dirty = true;
            match event {
                Event::Seen(name) => {
                    self.seen.insert(name);
                }
                Event::Status(s) if s.starts_with("error") => self.scan_error = s,
                Event::End(e) => {
                    self.scanner = None;
                    if !e.is_empty() {
                        self.scan_error = e
                    }
                }
                _ => {}
            }
        }
        self.session.pump(&mut self.belt, &mut self.seen, now) || dirty
    }
}
