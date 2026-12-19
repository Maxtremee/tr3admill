#[cfg(target_os = "macos")]
pub mod macos;
pub mod session;
#[cfg(any(test, target_os = "linux"))]
mod wsl;

use std::{process::Stdio, time::Duration};
use tokio::{
    io::{AsyncBufReadExt, AsyncWriteExt, BufReader},
    process::Command,
    sync::mpsc,
    task::JoinHandle,
    time::timeout,
};
pub enum Event {
    Seen(String),
    Status(String),
    Packet(Vec<u8>),
    End(String),
}

fn parse(line: &str) -> Option<Event> {
    let (kind, rest) = line.split_once(' ')?;
    match kind {
        "state" => Some(Event::Status(rest.into())),
        "rx" => Some(Event::Packet(hex::decode(rest).ok()?)),
        "seen" => Some(Event::Seen(rest.rsplit_once(" (")?.0.into())),
        _ => None,
    }
}

pub struct Link {
    pub events: mpsc::UnboundedReceiver<Event>,
    pub commands: mpsc::Sender<Vec<u8>>,
    task: JoinHandle<()>,
}
impl Drop for Link {
    fn drop(&mut self) {
        self.task.abort()
    }
}
impl Link {
    pub fn start(name: String) -> Self {
        let (send, events) = mpsc::unbounded_channel();
        let (commands, rx) = mpsc::channel(1);
        let task = tokio::spawn(async move {
            let result = relay(name, rx, &send).await;
            let _ = send.send(Event::End(
                result.err().map(|e| e.to_string()).unwrap_or_default(),
            ));
        });
        Self {
            events,
            commands,
            task,
        }
    }
}
async fn relay(
    name: String,
    mut commands: mpsc::Receiver<Vec<u8>>,
    send: &mpsc::UnboundedSender<Event>,
) -> anyhow::Result<()> {
    #[cfg(target_os = "macos")]
    let mut cmd = {
        let mut cmd = Command::new(std::env::current_exe()?);
        cmd.args(["--bridge", &name]);
        cmd
    };
    #[cfg(target_os = "linux")]
    let mut cmd = wsl::command(&name).await?;
    let mut child = cmd
        .kill_on_drop(true)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    let mut input = child.stdin.take().unwrap();
    let mut lines = BufReader::new(child.stdout.take().unwrap()).lines();
    let startup = tokio::time::sleep(Duration::from_secs(50));
    tokio::pin!(startup);
    let mut connected = false;
    loop {
        tokio::select! {
            _ = &mut startup, if !connected => anyhow::bail!("Bluetooth connection timed out"),
            line = lines.next_line() => {
                let Some(line) = line? else { break };
                if let Some(event) = parse(&line) {
                    if matches!(&event, Event::Status(s) if s == "connected") {
                        connected = true;
                    }
                    let _ = send.send(event);
                }
            }
            cmd = commands.recv() => {
                let Some(bytes) = cmd else { break };
                let line = format!("tx {}\n", hex::encode(bytes));
                timeout(Duration::from_secs(2), input.write_all(line.as_bytes())).await??;
            }
        }
    }
    Ok(())
}
#[test]
fn bridge_lines() {
    assert!(matches!(parse("seen FS (A) (-42 dBm, BLE)"),Some(Event::Seen(s)) if s=="FS (A)"));
    assert!(matches!(parse("rx 02ff"),Some(Event::Packet(v)) if v==[2,255]));
    assert!(parse("rx broken").is_none());
}
