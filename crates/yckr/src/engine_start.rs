use std::path::Path;
use std::process::{Command, ExitCode};

pub struct EngineStart;

impl EngineStart {
    #[cfg(unix)]
    pub fn run(binary: &Path, arguments: Vec<String>) -> ExitCode {
        use std::os::unix::process::CommandExt;
        let error = Command::new(binary).args(arguments).exec();
        eprintln!("yckr: cannot run {}: {error}", binary.display());
        ExitCode::from(1)
    }

    #[cfg(not(unix))]
    pub fn run(binary: &Path, arguments: Vec<String>) -> ExitCode {
        match Command::new(binary).args(arguments).status() {
            Ok(status) => {
                ExitCode::from(crate::product_exit::ProductExit::from_status(status).code)
            }
            Err(error) => {
                eprintln!("yckr: cannot run {}: {error}", binary.display());
                ExitCode::from(1)
            }
        }
    }
}
