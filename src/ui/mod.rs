mod dashboard;
mod dial;
mod settings;
use crate::{
    bluetooth::{Event, Link},
    controller::Controller,
    settings::{Settings, Store},
    t3,
};
use gpui::*;
use std::{
    collections::BTreeSet,
    time::{Duration, Instant},
};
use tokio::sync::mpsc;

pub struct Dashboard {
    belt: Controller,
    store: Option<Store>,
    editor: Option<settings::Editor>,
    seen: BTreeSet<String>,
    link: Option<Link>,
    scanner: Option<Link>,
    reconnect: Instant,
    poll: Option<Instant>,
    last_packet: Instant,
    threads: mpsc::UnboundedReceiver<anyhow::Result<t3::Summary>>,
    headline: String,
    details: Vec<String>,
    error: String,
}
impl Dashboard {
    pub fn new(demo: bool, cx: &mut Context<Self>) -> Self {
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
                            if app.pump() {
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
            details: if demo {
                vec!["3 active threads".into()]
            } else {
                vec![]
            },
            seen: BTreeSet::new(),
            link: None,
            scanner: None,
            editor: None,
            reconnect: Instant::now(),
            poll: None,
            last_packet: Instant::now(),
        }
    }
    fn reset(&mut self, delay: u64) {
        self.link = None;
        self.belt.disconnect();
        self.poll = None;
        self.reconnect = Instant::now() + Duration::from_secs(delay);
        if self.belt.settings.device.is_empty() {
            self.belt.status = "Choose your treadmill in Settings".into()
        }
    }
    fn pump(&mut self) -> bool {
        let now = Instant::now();
        let mut dirty = false;
        while let Ok(result) = self.threads.try_recv() {
            dirty = true;
            (self.headline, self.details) = match result {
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
            }
        }
        if self.link.is_none() && now >= self.reconnect && !self.belt.settings.device.is_empty() {
            self.link = Some(Link::start(self.belt.settings.device.clone()));
            self.belt.status = "Searching for treadmill…".into();
            dirty = true
        }
        while let Some(event) = self.scanner.as_mut().and_then(|l| l.events.try_recv().ok()) {
            dirty = true;
            match event {
                Event::Seen(name) => {
                    self.seen.insert(name);
                }
                Event::Status(s) if s.starts_with("error") => self.error = s,
                Event::End(e) => {
                    self.scanner = None;
                    if !e.is_empty() {
                        self.error = e
                    }
                }
                _ => {}
            }
        }
        while let Some(event) = self.link.as_mut().and_then(|l| l.events.try_recv().ok()) {
            dirty = true;
            match event {
                Event::Seen(name) => {
                    self.seen.insert(name);
                }
                Event::Status(s) => {
                    self.belt.status = match s.as_str() {
                        "connected" => {
                            self.poll = Some(now);
                            self.last_packet = now;
                            "Connected · Waiting for belt status…".into()
                        }
                        "scanning" => "Searching for treadmill…".into(),
                        "not found" => {
                            "Wake the treadmill and close the phone app. Retrying…".into()
                        }
                        "disconnected" => "Disconnected · Reconnecting…".into(),
                        _ => s,
                    }
                }
                Event::Packet(data) => {
                    if crate::fitshow::decode(&data).is_some() {
                        self.last_packet = now
                    }
                    self.belt.receive(&data)
                }
                Event::End(e) => {
                    if !e.is_empty() {
                        self.belt.status = format!("{e} · Retrying…")
                    } else if self.poll.is_some() {
                        self.belt.status = "Connection lost · Retrying…".into()
                    }
                    self.reset(3);
                }
            }
        }
        if self.poll.is_some_and(|t| t <= now) {
            self.poll = Some(now + Duration::from_millis(500));
            if now.duration_since(self.last_packet) > Duration::from_secs(20)
                || self
                    .link
                    .as_ref()
                    .unwrap()
                    .commands
                    .try_send(self.belt.tick())
                    .is_err()
            {
                self.belt.status = "Connection lost · Retrying…".into();
                self.reset(3);
                dirty = true
            }
        }
        dirty
    }
}
