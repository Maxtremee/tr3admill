use anyhow::{Result, anyhow};
use btleplug::{
    api::{
        Central, CentralEvent, CharPropFlags, Characteristic, Manager as _, Peripheral as _,
        WriteType, bleuuid::uuid_from_u16,
    },
    platform::{Manager, Peripheral},
};
use futures::StreamExt;
use std::{collections::BTreeSet, time::Duration};
use tokio::{
    io::{AsyncBufReadExt, BufReader},
    time::timeout,
};

const LIMIT: Duration = Duration::from_secs(20);
fn serial(
    chars: &BTreeSet<Characteristic>,
) -> Result<(&Characteristic, &Characteristic, WriteType)> {
    for (service, tx, rx) in [(0xfff0, 0xfff2, 0xfff1), (0xffe0, 0xffe1, 0xffe4)] {
        let find = |id| {
            chars
                .iter()
                .find(|c| c.service_uuid == uuid_from_u16(service) && c.uuid == uuid_from_u16(id))
        };
        if let (Some(w), Some(n)) = (find(tx), find(rx)) {
            let mode = if w.properties.contains(CharPropFlags::WRITE_WITHOUT_RESPONSE) {
                WriteType::WithoutResponse
            } else {
                WriteType::WithResponse
            };
            return Ok((w, n, mode));
        }
    }
    Err(anyhow!("No FitShow service"))
}
async fn relay(
    p: Peripheral,
    mut lines: tokio::io::Lines<BufReader<tokio::io::Stdin>>,
) -> Result<()> {
    println!("state connecting");
    timeout(LIMIT, p.connect()).await??;
    timeout(LIMIT, p.discover_services()).await??;
    let chars = p.characteristics();
    let (write, notify, mode) = serial(&chars)?;
    let mut notes = p.notifications().await?;
    timeout(LIMIT, p.subscribe(notify)).await??;

    println!("state connected");
    loop {
        tokio::select! {
            line = lines.next_line() => {
                let Some(line) = line? else { break };
                if let Some(hex) = line.strip_prefix("tx ") {
                    timeout(LIMIT, p.write(write, &hex::decode(hex)?, mode)).await??;
                }
            }
            note = notes.next() => {
                let Some(note) = note else { break };
                if note.uuid == notify.uuid { println!("rx {}", hex::encode(note.value)) }
            }
        }
    }
    Ok(())
}
pub async fn run(name: &str) -> Result<()> {
    let mut lines = BufReader::new(tokio::io::stdin()).lines();
    // No requests are sent before the connection is ready. EOF means the parent exited.
    let Some((p, mut events)) = (tokio::select! {
        _ = lines.next_line() => return Ok(()),
        result = scan(name) => result?,
    }) else {
        return Ok(());
    };
    let id = p.id();
    tokio::select! {
        result = relay(p, lines) => result?,
        _ = async {
            while let Some(event) = events.next().await {
                if matches!(event, CentralEvent::DeviceDisconnected(d) if d == id) { break }
            }
        } => {}
    }
    println!("state disconnected");
    Ok(())
}
type Events = std::pin::Pin<Box<dyn futures::Stream<Item = CentralEvent> + Send>>;
// btleplug 0.11 joins a different cached peripheral name and advertisement.
// Qt saved the advertisement, which is also the name we offer in Settings.
fn advertised_name(raw: &str) -> &str {
    raw.strip_suffix(']')
        .and_then(|v| v.split_once(" ["))
        .map(|(_, v)| v)
        .filter(|s| !s.is_empty())
        .unwrap_or(raw)
}
#[test]
fn legacy_device_name() {
    assert_eq!(advertised_name("Cached [FS-A]"), "FS-A");
    assert_ne!(advertised_name("Cached [FS-A2]"), "FS-A");
    assert_eq!(advertised_name("FS-B"), "FS-B");
}
async fn scan(name: &str) -> Result<Option<(Peripheral, Events)>> {
    println!("state scanning");
    let adapter = Manager::new()
        .await?
        .adapters()
        .await?
        .into_iter()
        .next()
        .ok_or_else(|| anyhow!("No Bluetooth adapter"))?;
    let mut events = adapter.events().await?;
    adapter.start_scan(Default::default()).await?;
    let mut seen = BTreeSet::new();
    let scan = async {
        while let Some(event) = events.next().await {
            if let CentralEvent::DeviceDiscovered(id) | CentralEvent::DeviceUpdated(id) = event {
                let Ok(p) = adapter.peripheral(&id).await else {
                    continue;
                };
                let Ok(Some(props)) = p.properties().await else {
                    continue;
                };
                let Some(local) = props
                    .local_name
                    .filter(|s| !s.is_empty() && !s.chars().any(char::is_control))
                else {
                    continue;
                };
                let local = advertised_name(&local);
                if seen.insert(local.to_owned()) {
                    println!("seen {local} ({} dBm, BLE)", props.rssi.unwrap_or_default())
                }
                if local == name {
                    return Some(p);
                }
            }
        }
        None
    };
    let found = timeout(
        if name.is_empty() {
            Duration::from_secs(8)
        } else {
            LIMIT
        },
        scan,
    )
    .await
    .ok()
    .flatten();
    adapter.stop_scan().await?;
    if found.is_none() && !name.is_empty() {
        println!("state not found")
    }
    Ok(found.map(|p| (p, events)))
}

#[test]
fn both_serial_layouts() {
    for (service, tx, rx, flags, expected) in [
        (
            0xfff0,
            0xfff2,
            0xfff1,
            CharPropFlags::WRITE_WITHOUT_RESPONSE,
            WriteType::WithoutResponse,
        ),
        (
            0xffe0,
            0xffe1,
            0xffe4,
            CharPropFlags::WRITE,
            WriteType::WithResponse,
        ),
    ] {
        let chars = [tx, rx]
            .map(|id| Characteristic {
                service_uuid: uuid_from_u16(service),
                uuid: uuid_from_u16(id),
                properties: flags,
                descriptors: Default::default(),
            })
            .into_iter()
            .collect();
        let (w, n, mode) = serial(&chars).unwrap();
        assert_eq!(w.uuid, uuid_from_u16(tx));
        assert_eq!(n.uuid, uuid_from_u16(rx));
        assert_eq!(mode, expected);
    }
}
