//! Append-only run event ledger and foreground supervised queue.
use crate::contracts::SCHEMA_VERSION;
use crate::discovery;
use crate::store::{self, Layout, RunLock};
use serde::{Deserialize, Serialize};
use std::fs::OpenOptions;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

fn acquire_queue_lock(dir: &Path) -> io::Result<RunLock> {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        match RunLock::acquire(dir, false) {
            Ok(lock) => return Ok(lock),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists && Instant::now() < deadline => {
                thread::sleep(Duration::from_millis(15));
            }
            Err(e) => return Err(e),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RunEvent {
    pub schema_version: u32,
    #[serde(default)]
    pub event_id: String,
    pub timestamp: u64,
    pub run_id: String,
    pub event: String,
    pub detail: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum QueueItemStatus {
    Pending,
    Running,
    Paused,
    Completed,
    Canceled,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueueItem {
    pub id: String,
    pub goal: String,
    pub dag: bool,
    pub mock: bool,
    pub max_calls: u32,
    pub status: QueueItemStatus,
    pub run_id: Option<String>,
    #[serde(default)]
    pub worker_pid: Option<u32>,
    #[serde(default)]
    pub error: Option<String>,
    pub created_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct QueueState {
    pub schema_version: u32,
    pub paused: bool,
    pub items: Vec<QueueItem>,
}

pub fn append_event(layout: &Layout, run_id: &str, event: &str, detail: &str) -> io::Result<()> {
    let event_id = store::unique_id();
    append_event_idempotent(layout, run_id, &event_id, event, detail)
}

pub fn append_event_idempotent(
    layout: &Layout,
    run_id: &str,
    event_id: &str,
    event: &str,
    detail: &str,
) -> io::Result<()> {
    let existing = read_events(layout, run_id)?;
    if !event_id.is_empty() && existing.iter().any(|e| e.event_id == event_id) {
        return Ok(());
    }
    let dir = layout.run_dir(run_id, false)?;
    let path = dir.join("events.jsonl");
    let rec = RunEvent {
        schema_version: SCHEMA_VERSION,
        event_id: event_id.to_owned(),
        timestamp: discovery::now(),
        run_id: run_id.to_owned(),
        event: event.to_owned(),
        detail: detail.to_owned(),
    };
    let line = serde_json::to_string(&rec).map_err(|e| store::invalid(&e.to_string()))?;
    let mut file = OpenOptions::new().create(true).append(true).open(&path)?;
    writeln!(file, "{line}")?;
    file.sync_all()?;
    Ok(())
}

pub fn read_events(layout: &Layout, run_id: &str) -> io::Result<Vec<RunEvent>> {
    let dir = layout.run_dir(run_id, false)?;
    let path = dir.join("events.jsonl");
    if !path.exists() {
        return Ok(vec![]);
    }
    let bytes = store::read(&path)?;
    let text = String::from_utf8(bytes).map_err(|_| store::invalid("events.jsonl not UTF-8"))?;
    let mut out = Vec::new();
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        out.push(serde_json::from_str(line).map_err(|e| store::invalid(&e.to_string()))?);
    }
    Ok(out)
}

fn queue_path(layout: &Layout) -> PathBuf {
    layout.local.join("queue.json")
}

pub fn load_queue(layout: &Layout) -> io::Result<QueueState> {
    let path = queue_path(layout);
    if !path.exists() {
        return Ok(QueueState {
            schema_version: SCHEMA_VERSION,
            paused: false,
            items: vec![],
        });
    }
    store::read_json(&path)
}

pub fn save_queue(layout: &Layout, state: &QueueState) -> io::Result<()> {
    store::write_json(&queue_path(layout), state)
}

pub fn enqueue(
    layout: &Layout,
    goal: &str,
    dag: bool,
    mock: bool,
    max_calls: u32,
) -> io::Result<QueueItem> {
    if goal.trim().is_empty() {
        return Err(store::invalid("queue goal cannot be empty"));
    }
    let _lock = acquire_queue_lock(&layout.local)?;
    let mut q = load_queue(layout)?;
    let item = QueueItem {
        id: store::unique_id(),
        goal: goal.to_owned(),
        dag,
        mock,
        max_calls: max_calls.clamp(1, 12),
        status: QueueItemStatus::Pending,
        run_id: None,
        worker_pid: None,
        error: None,
        created_at: discovery::now(),
    };
    q.items.push(item.clone());
    save_queue(layout, &q)?;
    Ok(item)
}

pub fn set_paused(layout: &Layout, paused: bool) -> io::Result<QueueState> {
    let _lock = acquire_queue_lock(&layout.local)?;
    let mut q = load_queue(layout)?;
    q.paused = paused;
    save_queue(layout, &q)?;
    Ok(q)
}

pub fn cancel_pending(layout: &Layout) -> io::Result<QueueState> {
    let _lock = acquire_queue_lock(&layout.local)?;
    let mut q = load_queue(layout)?;
    for item in &mut q.items {
        if matches!(
            item.status,
            QueueItemStatus::Pending | QueueItemStatus::Paused
        ) {
            item.status = QueueItemStatus::Canceled;
        }
    }
    save_queue(layout, &q)?;
    Ok(q)
}

pub fn claim_next(layout: &Layout) -> io::Result<Option<QueueItem>> {
    let _lock = acquire_queue_lock(&layout.local)?;
    let mut q = load_queue(layout)?;
    if q.paused {
        return Ok(None);
    }
    let Some(item) = q
        .items
        .iter_mut()
        .find(|i| i.status == QueueItemStatus::Pending)
    else {
        return Ok(None);
    };
    item.status = QueueItemStatus::Running;
    item.worker_pid = Some(std::process::id());
    let claimed = item.clone();
    save_queue(layout, &q)?;
    Ok(Some(claimed))
}

pub fn complete_item(
    layout: &Layout,
    item_id: &str,
    status: QueueItemStatus,
    run_id: Option<String>,
    error: Option<String>,
) -> io::Result<QueueState> {
    let _lock = acquire_queue_lock(&layout.local)?;
    let mut q = load_queue(layout)?;
    let Some(item) = q.items.iter_mut().find(|i| i.id == item_id) else {
        return Err(store::invalid("unknown queue item id"));
    };
    item.status = status;
    item.run_id = run_id;
    item.error = error;
    item.worker_pid = None;
    save_queue(layout, &q)?;
    Ok(q)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appends_verifies_events_and_manages_queue() {
        let dir = std::env::temp_dir().join(format!("crewweave-ldg-{}", store::unique_id()));
        std::fs::create_dir_all(&dir).unwrap();
        let layout = Layout::open(&dir).unwrap();
        layout.run_dir("run-1", true).unwrap();

        append_event(&layout, "run-1", "started", "task=plan").unwrap();
        append_event(&layout, "run-1", "submitted", "task=plan").unwrap();
        let evs = read_events(&layout, "run-1").unwrap();
        assert_eq!(evs.len(), 2);

        let item = enqueue(&layout, "Draft report", true, true, 3).unwrap();
        assert_eq!(item.status, QueueItemStatus::Pending);
        let q = set_paused(&layout, true).unwrap();
        assert!(q.paused);
        let q2 = cancel_pending(&layout).unwrap();
        assert_eq!(q2.items[0].status, QueueItemStatus::Canceled);
        let _ = std::fs::remove_dir_all(dir);
    }
}
