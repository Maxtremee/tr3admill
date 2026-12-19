use anyhow::{Result, ensure};
use rusqlite::{Connection, OpenFlags};
use serde::Deserialize;
use std::{path::Path, time::Duration};
use tokio::{process::Command, task::JoinSet, time::timeout};

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Thread {
    title: String,
    status: String,
    parent_thread_id: Option<String>,
    #[serde(default)]
    settled: bool,
    #[serde(default)]
    snoozed: bool,
    #[serde(default)]
    waiting_for_input: bool,
}
#[derive(Default)]
pub struct Summary {
    pub running: usize,
    pub attention: Vec<String>,
}
impl Summary {
    fn add(&mut self, threads: Vec<Thread>) {
        for t in threads {
            if t.parent_thread_id.is_some_and(|id| !id.is_empty()) || t.settled || t.snoozed {
                continue;
            }
            if t.waiting_for_input
                || matches!(
                    t.status.as_str(),
                    "completed"
                        | "failed"
                        | "interrupted"
                        | "cancelled"
                        | "rolled_back"
                        | "waiting"
                )
            {
                self.attention.push(t.title)
            } else if matches!(
                t.status.as_str(),
                "preparing" | "queued" | "starting" | "running"
            ) {
                self.running += 1
            }
        }
    }
    pub fn fast(&self) -> bool {
        self.attention.is_empty()
    }
}
pub async fn fetch(home: &Path) -> Result<Summary> {
    let root = home.join(".t3");
    let mut cli = root.join("bin/t3");
    if !cli.is_file() {
        let state: serde_json::Value =
            serde_json::from_slice(&std::fs::read(root.join("runtime/service-state.json"))?)?;
        cli = root
            .join("runtime/versions")
            .join(
                state["activeVersion"]
                    .as_str()
                    .ok_or_else(|| anyhow::anyhow!("No T3 version"))?,
            )
            .join("t3");
    }
    let projects = {
        let db = Connection::open_with_flags(
            root.join("userdata/statev2.sqlite"),
            OpenFlags::SQLITE_OPEN_READ_ONLY,
        )?;
        let mut stmt=db.prepare("select project_id from projection_projects where deleted_at is null and archived_at is null")?;
        stmt.query_map([], |r| r.get::<_, String>(0))?
            .collect::<rusqlite::Result<Vec<_>>>()?
    };
    let mut jobs = JoinSet::new();
    let mut summary = Summary::default();
    let mut results = Vec::new();
    for (i, id) in projects.into_iter().enumerate() {
        let cli = cli.clone();
        jobs.spawn(async move {
            let out = timeout(
                Duration::from_secs(20),
                Command::new(cli)
                    .args(["thread", "list", "--project", &id, "--json"])
                    .kill_on_drop(true)
                    .output(),
            )
            .await??;
            ensure!(
                out.status.success(),
                "T3 failed: {}",
                String::from_utf8_lossy(&out.stderr)
            );
            Ok::<_, anyhow::Error>((i, serde_json::from_slice::<Vec<Thread>>(&out.stdout)?))
        });
        if jobs.len() >= 16 {
            results.push(jobs.join_next().await.unwrap()??)
        }
    }
    while let Some(job) = jobs.join_next().await {
        results.push(job??)
    }
    results.sort_by_key(|r| r.0);
    for (_, threads) in results {
        summary.add(threads)
    }
    Ok(summary)
}
#[test]
fn classification() {
    let mut s = Summary::default();
    assert!(s.fast());
    s.add(serde_json::from_str(r#"[{"title":"child","status":"failed","parentThreadId":"p"},{"title":"done","status":"completed","settled":true},{"title":"later","status":"waiting","snoozed":true},{"title":"a","status":"queued"}]"#).unwrap());
    assert!(s.fast());
    assert_eq!(s.running, 1);
    s.add(serde_json::from_str(r#"[{"title":"input","status":"running","waitingForInput":true},{"title":"done","status":"completed"}]"#).unwrap());
    assert!(!s.fast());
    assert_eq!(s.attention, ["input", "done"]);
    assert_eq!(s.running, 1);
}

#[tokio::test]
#[ignore = "reads local T3 projects and runs the installed CLI"]
async fn local_cli() -> Result<()> {
    fetch(&std::env::home_dir().unwrap()).await?;
    Ok(())
}
