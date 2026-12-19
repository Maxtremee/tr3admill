use super::{Event, Link};
use crate::controller::Controller;
use std::{
    collections::BTreeSet,
    time::{Duration, Instant},
};

pub const SEARCHING: &str = "Searching for treadmill…";

pub struct Session {
    link: Option<Link>,
    reconnect: Instant,
    poll: Option<Instant>,
    last_packet: Instant,
}
impl Session {
    pub fn new() -> Self {
        let now = Instant::now();
        Self {
            link: None,
            reconnect: now,
            poll: None,
            last_packet: now,
        }
    }
    pub fn switch(&mut self, belt: &mut Controller) {
        self.reset(belt, Instant::now());
    }
    fn reset(&mut self, belt: &mut Controller, retry: Instant) {
        self.link = None;
        belt.disconnect();
        self.poll = None;
        self.reconnect = retry;
        if belt.settings.device.is_empty() {
            belt.status = "Choose your treadmill in Settings".into()
        }
    }

    pub fn pump(
        &mut self,
        belt: &mut Controller,
        seen: &mut BTreeSet<String>,
        now: Instant,
    ) -> bool {
        let mut dirty = false;
        if self.link.is_none() && now >= self.reconnect && !belt.settings.device.is_empty() {
            self.link = Some(Link::start(belt.settings.device.clone()));
            belt.status = SEARCHING.into();
            dirty = true
        }
        while let Some(event) = self.link.as_mut().and_then(|l| l.events.try_recv().ok()) {
            dirty = true;
            match event {
                Event::Seen(name) => {
                    seen.insert(name);
                }
                Event::Status(s) => {
                    belt.status = match s.as_str() {
                        "connected" => {
                            self.poll = Some(now);
                            self.last_packet = now;
                            "Connected · Waiting for belt status…".into()
                        }
                        "scanning" => SEARCHING.into(),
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
                    belt.receive(&data)
                }
                Event::End(e) => {
                    if !e.is_empty() {
                        belt.status = format!("{e} · Retrying…")
                    } else if self.poll.is_some() {
                        belt.status = "Connection lost · Retrying…".into()
                    }
                    self.reset(belt, now + Duration::from_secs(3));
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
                    .try_send(belt.tick())
                    .is_err()
            {
                belt.status = "Connection lost · Retrying…".into();
                self.reset(belt, now + Duration::from_secs(3));
                dirty = true
            }
        }
        dirty
    }
}

#[tokio::test]
async fn poll_and_reconnect_timing() {
    use tokio::sync::mpsc;
    let (tx, events) = mpsc::unbounded_channel();
    let (commands, mut rx) = mpsc::channel(1);
    let mut session = Session::new();
    session.link = Some(Link {
        events,
        commands,
        task: tokio::spawn(std::future::pending()),
    });
    let mut belt = Controller::default();
    belt.settings.device = "FS-Test".into();
    let mut seen = BTreeSet::new();
    let now = Instant::now();
    tx.send(Event::Status("connected".into())).unwrap();
    tx.send(Event::Packet(crate::fitshow::frame(&[81, 0])))
        .unwrap();
    session.pump(&mut belt, &mut seen, now);
    assert_eq!(rx.try_recv().unwrap(), [2, 81, 81, 3]);
    belt.action();
    session.pump(&mut belt, &mut seen, now + Duration::from_millis(499));
    assert!(rx.try_recv().is_err());
    session.pump(&mut belt, &mut seen, now + Duration::from_millis(500));
    assert_eq!(
        rx.try_recv().unwrap(),
        crate::fitshow::frame(crate::fitshow::START)
    );
    tx.send(Event::End("lost".into())).unwrap();
    session.pump(&mut belt, &mut seen, now + Duration::from_secs(1));
    assert!(!belt.enabled());
    session.pump(&mut belt, &mut seen, now + Duration::from_millis(3999));
    assert_eq!(session.reconnect, now + Duration::from_secs(4));
    assert!(session.link.is_none());
}
