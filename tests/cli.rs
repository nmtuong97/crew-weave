use std::fs;
use std::process::Command;

#[test]
fn cli_mock_workflow_never_needs_an_installed_provider() {
    let path =
        std::env::temp_dir().join(format!("crewweave-cli-{}", crewweave::store::unique_id()));
    fs::create_dir(&path).unwrap();
    let exe = env!("CARGO_BIN_EXE_crewweave");
    let init = Command::new(exe)
        .current_dir(&path)
        .args(["init", "--goal", "Create a sample report"])
        .output()
        .unwrap();
    assert!(
        init.status.success(),
        "{}",
        String::from_utf8_lossy(&init.stderr)
    );
    let run = Command::new(exe)
        .current_dir(&path)
        .args(["run", "--mock", "--goal", "Create a sample report"])
        .output()
        .unwrap();
    assert!(
        run.status.success(),
        "{}",
        String::from_utf8_lossy(&run.stderr)
    );
    let state: serde_json::Value = serde_json::from_slice(&run.stdout).unwrap();
    assert_eq!(state["calls_used"], 3);
    assert_eq!(state["tasks"][0]["status"], "accepted");
    assert_eq!(state["tasks"][2]["status"], "accepted");
    let id = state["id"].as_str().unwrap();
    let resume = Command::new(exe)
        .current_dir(&path)
        .args(["resume", id, "--mock"])
        .output()
        .unwrap();
    assert!(
        resume.status.success(),
        "{}",
        String::from_utf8_lossy(&resume.stderr)
    );
    let resumed: serde_json::Value = serde_json::from_slice(&resume.stdout).unwrap();
    assert_eq!(resumed["calls_used"], 3);
    fs::remove_dir_all(path).unwrap();
}
