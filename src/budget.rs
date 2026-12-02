//! Shared durable campaign budget ledger with atomic pre-launch reservations.
use crate::contracts::SCHEMA_VERSION;
use crate::discovery;
use crate::store::{self, Layout, RunLock};
use serde::{Deserialize, Serialize};
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

fn acquire_lock_with_retry(lock_dir: &Path) -> io::Result<RunLock> {
    let deadline = Instant::now() + Duration::from_secs(5);
    loop {
        match RunLock::acquire(lock_dir, false) {
            Ok(lock) => return Ok(lock),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists && Instant::now() < deadline => {
                thread::sleep(Duration::from_millis(15));
            }
            Err(e) => return Err(e),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReservationState {
    Reserved,
    Started,
    Completed,
    Failed,
    UnknownInterrupted,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Reservation {
    pub id: String,
    pub run_id: String,
    pub task_id: String,
    pub state: ReservationState,
    pub reserved_at: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CampaignBudget {
    pub schema_version: u32,
    pub campaign_id: String,
    pub max_calls: u32,
    pub calls_reserved: u32,
    pub hard_monetary_cap_usd: Option<f64>,
    pub reservations: Vec<Reservation>,
    pub created_at: u64,
    pub updated_at: u64,
}

fn campaigns_dir(layout: &Layout) -> io::Result<PathBuf> {
    let dir = layout.local.join("campaigns");
    store::safe_dir(&dir)?;
    Ok(dir)
}

fn campaign_path(layout: &Layout, campaign_id: &str) -> io::Result<PathBuf> {
    if campaign_id.is_empty()
        || campaign_id.len() > 64
        || !campaign_id
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err(store::invalid("invalid campaign id"));
    }
    Ok(campaigns_dir(layout)?.join(format!("{campaign_id}.json")))
}

pub fn init_campaign(
    layout: &Layout,
    campaign_id: &str,
    max_calls: u32,
    hard_monetary_cap_usd: Option<f64>,
) -> io::Result<CampaignBudget> {
    if max_calls == 0 || max_calls > 1000 {
        return Err(store::invalid("campaign max_calls must be 1..=1000"));
    }
    if hard_monetary_cap_usd.is_some() {
        return Err(store::invalid(
            "hard monetary cap requested but provider cost is unknown; fail closed",
        ));
    }
    let path = campaign_path(layout, campaign_id)?;
    let lock_dir = campaigns_dir(layout)?;
    let _lock = acquire_lock_with_retry(&lock_dir)?;
    if path.exists() {
        // Existing campaign budget survives restarts and new runs; never reset limit!
        return store::read_json(&path);
    }
    let now = discovery::now();
    let budget = CampaignBudget {
        schema_version: SCHEMA_VERSION,
        campaign_id: campaign_id.to_owned(),
        max_calls,
        calls_reserved: 0,
        hard_monetary_cap_usd: None,
        reservations: vec![],
        created_at: now,
        updated_at: now,
    };
    store::write_json(&path, &budget)?;
    Ok(budget)
}

pub fn ensure_campaign(
    layout: &Layout,
    campaign_id: &str,
    max_calls: u32,
    hard_monetary_cap_usd: Option<f64>,
) -> io::Result<CampaignBudget> {
    init_campaign(layout, campaign_id, max_calls, hard_monetary_cap_usd)
}

pub fn load_campaign(layout: &Layout, campaign_id: &str) -> io::Result<CampaignBudget> {
    let path = campaign_path(layout, campaign_id)?;
    store::read_json(&path)
}

pub fn reserve(
    layout: &Layout,
    campaign_id: &str,
    run_id: &str,
    task_id: &str,
) -> io::Result<String> {
    let path = campaign_path(layout, campaign_id)?;
    let lock_dir = campaigns_dir(layout)?;
    let _lock = acquire_lock_with_retry(&lock_dir)?;
    let mut budget: CampaignBudget = store::read_json(&path)?;
    if budget.calls_reserved >= budget.max_calls {
        return Err(store::invalid(
            "campaign budget exhausted; no fallback or reset permitted",
        ));
    }
    // Prevent duplicate dispatch for the same (run_id, task_id) if still active.
    if budget.reservations.iter().any(|r| {
        r.run_id == run_id
            && r.task_id == task_id
            && matches!(
                r.state,
                ReservationState::Reserved | ReservationState::Started
            )
    }) {
        return Err(store::invalid("duplicate active reservation for task"));
    }
    let res_id = store::unique_id();
    budget.calls_reserved += 1;
    budget.updated_at = discovery::now();
    budget.reservations.push(Reservation {
        id: res_id.clone(),
        run_id: run_id.to_owned(),
        task_id: task_id.to_owned(),
        state: ReservationState::Reserved,
        reserved_at: budget.updated_at,
    });
    store::write_json(&path, &budget)?;
    Ok(res_id)
}

pub fn transition(
    layout: &Layout,
    campaign_id: &str,
    reservation_id: &str,
    new_state: ReservationState,
) -> io::Result<CampaignBudget> {
    let path = campaign_path(layout, campaign_id)?;
    let lock_dir = campaigns_dir(layout)?;
    let _lock = acquire_lock_with_retry(&lock_dir)?;
    let mut budget: CampaignBudget = store::read_json(&path)?;
    let Some(res) = budget
        .reservations
        .iter_mut()
        .find(|r| r.id == reservation_id)
    else {
        return Err(store::invalid("unknown budget reservation id"));
    };
    res.state = new_state;
    budget.updated_at = discovery::now();
    store::write_json(&path, &budget)?;
    Ok(budget)
}

pub fn mark_interrupted(
    layout: &Layout,
    campaign_id: &str,
    run_id: &str,
    task_id: &str,
) -> io::Result<()> {
    let path = campaign_path(layout, campaign_id)?;
    if !path.exists() {
        return Ok(());
    }
    let lock_dir = campaigns_dir(layout)?;
    let _lock = acquire_lock_with_retry(&lock_dir)?;
    let mut budget: CampaignBudget = store::read_json(&path)?;
    let mut changed = false;
    for res in &mut budget.reservations {
        if res.run_id == run_id
            && res.task_id == task_id
            && matches!(
                res.state,
                ReservationState::Reserved | ReservationState::Started
            )
        {
            res.state = ReservationState::UnknownInterrupted;
            changed = true;
        }
    }
    if changed {
        budget.updated_at = discovery::now();
        store::write_json(&path, &budget)?;
    }
    Ok(())
}

pub fn list_campaigns(layout: &Layout) -> io::Result<Vec<CampaignBudget>> {
    let dir = campaigns_dir(layout)?;
    let mut out = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.extension().is_some_and(|e| e == "json") {
            if let Ok(b) = store::read_json::<CampaignBudget>(&path) {
                out.push(b);
            }
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(tag: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("crewweave-bgt-{tag}-{}", store::unique_id()));
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn campaign_budget_survives_new_runs_and_blocks_overrun() {
        let dir = temp_dir("cap");
        let layout = Layout::open(&dir).unwrap();

        // Rejects hard monetary cap when cost is unknown.
        assert!(init_campaign(&layout, "c1", 3, Some(5.0)).is_err());

        let b = init_campaign(&layout, "c1", 2, None).unwrap();
        assert_eq!(b.max_calls, 2);

        // Re-initializing existing campaign does NOT reset its limit or count.
        let r1 = reserve(&layout, "c1", "run-1", "plan").unwrap();
        transition(&layout, "c1", &r1, ReservationState::UnknownInterrupted).unwrap();
        let b_again = init_campaign(&layout, "c1", 10, None).unwrap();
        assert_eq!(b_again.max_calls, 2);
        assert_eq!(b_again.calls_reserved, 1);

        // Duplicate active dispatch is rejected; new run consumes last slot.
        let r2 = reserve(&layout, "c1", "run-2", "plan").unwrap();
        assert!(reserve(&layout, "c1", "run-2", "plan").is_err());
        transition(&layout, "c1", &r2, ReservationState::Completed).unwrap();

        // Exhausted campaign budget rejects run-3.
        assert!(reserve(&layout, "c1", "run-3", "plan").is_err());
        let _ = fs::remove_dir_all(dir);
    }
}
