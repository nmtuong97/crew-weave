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

#[test]
fn trusted_external_adapter_can_be_registered_and_removed_without_rebuilding_core() {
    let root = std::env::temp_dir().join(format!(
        "crewweave-plugin-{}",
        crewweave::store::unique_id()
    ));
    fs::create_dir(&root).unwrap();
    struct Cleanup(std::path::PathBuf);
    impl Drop for Cleanup {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    let _cleanup = Cleanup(root.clone());
    let project = root.join("project");
    fs::create_dir(&project).unwrap();
    let source = root.join("fixture.rs");
    let plugin = root.join("fixture.exe");
    fs::write(&source, r##"
use std::io::{self, Read};
fn main() {
    match std::env::args().nth(1).as_deref() {
        Some("--version") => println!("fixture 1.0"),
        Some("crewweave-inspect-v1") => println!("{}", r#"{"schema_version":1,"provider":"fixture","models":[{"id":"fixture-mini","displayName":"Fixture Mini","inputModalities":["text"]}]}"#),
        Some("crewweave-execute-v1") => {
            let mut input = String::new();
            io::stdin().read_to_string(&mut input).unwrap();
            assert!(input.contains("fixture-mini"));
            assert!(input.contains("provider_native_review"));
            println!("{}", r#"{"schema_version":1,"provider":"fixture","model":"fixture-mini","response":"Fixture deliverable","session_id":null,"elapsed_ms":0,"input_tokens":null,"output_tokens":null}"#);
        }
        _ => std::process::exit(2),
    }
}
"##).unwrap();
    let compiler = Command::new("rustc")
        .arg(&source)
        .arg("-o")
        .arg(&plugin)
        .output()
        .unwrap();
    assert!(
        compiler.status.success(),
        "{}",
        String::from_utf8_lossy(&compiler.stderr)
    );
    let registration = format!("fixture={}", plugin.display());
    let exe = env!("CARGO_BIN_EXE_crewweave");
    let run = |args: &[&str]| {
        let output = Command::new(exe)
            .current_dir(&project)
            .args(args)
            .output()
            .unwrap();
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        serde_json::from_slice::<serde_json::Value>(&output.stdout).unwrap()
    };
    let inventory = run(&["scan", "--adapter", &registration, "--probe", "fixture"]);
    assert!(inventory["providers"]
        .as_array()
        .unwrap()
        .iter()
        .any(|p| p["id"] == "fixture" && p["status"] == "verified"));
    let _approved = run(&[
        "team",
        "approve",
        "--yes",
        "--goal",
        "Fixture report",
        "--live",
        "fixture",
        "--adapter",
        &registration,
        "--native-review",
        "--allow-manual",
    ]);
    let state = run(&[
        "run",
        "--goal",
        "Fixture report",
        "--live",
        "fixture",
        "--adapter",
        &registration,
        "--native-review",
        "--allow-manual",
    ]);
    assert_eq!(state["calls_used"], 3);
    assert_eq!(state["tasks"][2]["status"], "submitted");
    let id = state["id"].as_str().unwrap();
    let accepted = run(&["accept", id, "--yes"]);
    assert_eq!(accepted["tasks"][2]["status"], "accepted");
    let removed = run(&["models"]);
    assert!(!removed["providers"]
        .as_array()
        .unwrap()
        .iter()
        .any(|p| p["id"] == "fixture"));
}
