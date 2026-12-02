use std::process::ExitCode;

const HELP: &str = "CrewWeave (pre-MVP)\n\nUsage: crewweave [--help | --version]\n\nDiscovery and orchestration are not implemented yet.";

fn command(args: &[String]) -> Result<String, String> {
    match args {
        [] => Ok(HELP.to_owned()),
        [flag] if flag == "--help" || flag == "-h" => Ok(HELP.to_owned()),
        [flag] if flag == "--version" || flag == "-V" => {
            Ok(format!("crewweave {}", env!("CARGO_PKG_VERSION")))
        }
        _ => Err("Unsupported arguments. Run crewweave --help.".to_owned()),
    }
}

fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match command(&args) {
        Ok(output) => {
            println!("{output}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::command;

    #[test]
    fn help_describes_pre_mvp_status() {
        let output = command(&["--help".to_owned()]);
        assert!(matches!(output, Ok(text) if text.contains("not implemented yet")));
    }

    #[test]
    fn version_is_reported() {
        let output = command(&["--version".to_owned()]);
        assert_eq!(output, Ok(format!("crewweave {}", env!("CARGO_PKG_VERSION"))));
    }

    #[test]
    fn unimplemented_commands_fail() {
        assert!(command(&["init".to_owned()]).is_err());
    }
}
