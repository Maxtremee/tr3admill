#!/usr/bin/env python3
"""Prints one JSON line: which speed T3 Code's threads call for.

target: "slow" if any watched thread is finished or waiting on you,
        "fast" otherwise: nothing needs you, whether threads are running or not.
Watched = top-level, not settled, not snoozed.
"""
import json
import sqlite3
import subprocess
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

T3_HOME = Path.home() / ".t3"
BUSY = {"preparing", "queued", "starting", "running"}
NEEDS_YOU = {"completed", "failed", "interrupted", "cancelled", "rolled_back", "waiting"}


def decide(threads):
    watched = [t for t in threads if not t.get("parentThreadId") and not t.get("settled") and not t.get("snoozed")]
    attention = [t["title"] for t in watched if t.get("waitingForInput") or t["status"] in NEEDS_YOU]
    running = sum(1 for t in watched if t["status"] in BUSY and not t.get("waitingForInput"))
    target = "slow" if attention else "fast"
    return {"target": target, "attention": attention, "running": running}


def fetch():
    t3 = T3_HOME / "bin/t3"  # desktop launcher
    if not t3.is_file():
        version = json.loads((T3_HOME / "runtime/service-state.json").read_text())["activeVersion"]
        t3 = T3_HOME / "runtime/versions" / version / "t3"
    db = sqlite3.connect(f"file:{T3_HOME}/userdata/statev2.sqlite?mode=ro", uri=True)
    projects = [r[0] for r in db.execute(
        "select project_id from projection_projects where deleted_at is null and archived_at is null")]
    db.close()

    def list_threads(project):
        out = subprocess.run([t3, "thread", "list", "--project", project, "--json"],
                             capture_output=True, text=True, timeout=20, check=True).stdout
        return json.loads(out)

    with ThreadPoolExecutor() as pool:
        return [t for threads in pool.map(list_threads, projects) for t in threads]


def demo():
    def t(status, **kw):
        return {"title": status, "status": status, **kw}
    assert decide([]) == {"target": "fast", "attention": [], "running": 0}
    assert decide([t("running"), t("running")])["target"] == "fast"
    assert decide([t("running"), t("completed")])["target"] == "slow"
    assert decide([t("running"), t("completed", settled=True)])["target"] == "fast"
    assert decide([t("running"), t("failed", snoozed=True)])["target"] == "fast"
    assert decide([t("running"), t("completed", parentThreadId="x")])["target"] == "fast"
    assert decide([t("running", waitingForInput=True)])["target"] == "slow"
    assert decide([t("idle")])["target"] == "fast"
    print("ok")


if __name__ == "__main__":
    if sys.argv[1:] == ["--test"]:
        demo()
    else:
        try:
            print(json.dumps(decide(fetch())))
        except Exception as e:  # the GUI shows this instead of a speed
            print(json.dumps({"error": f"{type(e).__name__}: {e}"}))
