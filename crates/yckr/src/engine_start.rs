use std::path::Path;
use std::process::{Command, ExitCode};

use crate::engine_lock::EngineLock;

pub struct EngineStart;

impl EngineStart {
    #[cfg(unix)]
    pub fn run(binary: &Path, arguments: Vec<String>, lock: &EngineLock) -> ExitCode {
        use std::os::unix::process::CommandExt;
        if let Err(error) = lock.keep_across_exec() {
            eprintln!("yckr: {error}");
            return ExitCode::from(1);
        }
        let error = Command::new(binary).args(arguments).exec();
        eprintln!("yckr: cannot run {}: {error}", binary.display());
        ExitCode::from(1)
    }

    #[cfg(not(unix))]
    pub fn run(binary: &Path, arguments: Vec<String>, _lock: &EngineLock) -> ExitCode {
        match Command::new(binary).args(arguments).status() {
            Ok(status) if status.success() => ExitCode::SUCCESS,
            Ok(status) => ExitCode::from(status.code().unwrap_or(1) as u8),
            Err(error) => {
                eprintln!("yckr: cannot run {}: {error}", binary.display());
                ExitCode::from(1)
            }
        }
    }
}
