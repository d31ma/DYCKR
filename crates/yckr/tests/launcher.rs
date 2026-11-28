#![cfg(unix)]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Output};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use sha2::{Digest, Sha256};

struct Sandbox {
    root: PathBuf,
}

impl Sandbox {
    const VERSION: &'static str = "v0.0.0-test";
    const WAIT: Duration = Duration::from_secs(20);

    fn new(name: &str, engine_body: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|time| time.as_nanos())
            .unwrap_or_default();
        let root =
            std::env::temp_dir().join(format!("yckr-test-{name}-{}-{nanos}", std::process::id()));
        let sandbox = Self { root };
        sandbox.add_version(Self::VERSION, engine_body);
        sandbox
    }

    fn engine_folder_of(&self, version: &str) -> PathBuf {
        self.root.join("cache/kw").join(version)
    }

    fn engine(&self) -> PathBuf {
        self.engine_folder_of(Self::VERSION).join("kwyckr")
    }

    fn file(&self, name: &str) -> PathBuf {
        self.root.join(name)
    }

    fn add_version(&self, version: &str, body: &str) {
        let folder = self.engine_folder_of(version);
        fs::create_dir_all(&folder).expect("engine folder");
        let script = format!("#!/bin/sh\n{body}\n");
        let engine = folder.join("kwyckr");
        fs::write(&engine, &script).expect("engine script");
        fs::set_permissions(&engine, fs::Permissions::from_mode(0o755)).expect("engine mode");
        let digest: String = Sha256::digest(script.as_bytes())
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        fs::write(folder.join("kwyckr.sha256"), format!("{digest}\n")).expect("engine record");
    }

    fn run_with(&self, arguments: &[&str], environment_version: &str) -> Output {
        Command::new(env!("CARGO_BIN_EXE_yckr"))
            .args(arguments)
            .env("YCKR_CACHE_DIR", self.root.join("cache"))
            .env("YCKR_KW_VERSION", environment_version)
            .env("SANDBOX", &self.root)
            .output()
            .expect("run yckr")
    }

    fn command(&self) -> Command {
        let mut command = Command::new(env!("CARGO_BIN_EXE_yckr"));
        command
            .arg("--kw")
            .arg("build")
            .env("YCKR_CACHE_DIR", self.root.join("cache"))
            .env("YCKR_KW_VERSION", Self::VERSION)
            .env("SANDBOX", &self.root);
        command
    }

    fn run(&self) -> Output {
        self.command().output().expect("run yckr")
    }

    fn start(&self) -> Child {
        self.command().spawn().expect("start yckr")
    }

    fn wait_for(&self, path: &Path) -> bool {
        let start = Instant::now();
        while start.elapsed() < Self::WAIT {
            if path.exists() {
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        false
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::write(self.file("release"), "");
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn the_engine_replaces_the_launcher_process() {
    let sandbox = Sandbox::new("exec", "echo $$ > \"$SANDBOX/pid\"");
    let mut launcher = sandbox.start();
    let launcher_pid = launcher.id();
    let status = launcher.wait().expect("wait for yckr");
    let engine_pid = fs::read_to_string(sandbox.file("pid")).expect("engine pid");
    assert!(status.success());
    assert_eq!(engine_pid.trim(), launcher_pid.to_string());
}

#[test]
fn the_engine_exit_code_reaches_the_caller() {
    let sandbox = Sandbox::new("exit", "exit 7");
    let output = sandbox.run();
    assert_eq!(output.status.code(), Some(7));
}

#[test]
fn the_engine_gets_the_arguments_without_the_product_flag() {
    let sandbox = Sandbox::new("args", "echo \"$*\" > \"$SANDBOX/args\"");
    let output = sandbox.run();
    let arguments = fs::read_to_string(sandbox.file("args")).expect("engine arguments");
    assert!(output.status.success());
    assert_eq!(arguments.trim(), "build");
}

#[test]
fn a_changed_engine_file_is_refused_at_start() {
    let sandbox = Sandbox::new("checksum", "touch \"$SANDBOX/ran\"");
    fs::write(
        sandbox.engine(),
        "#!/bin/sh\ntouch \"$SANDBOX/ran\"\necho changed\n",
    )
    .expect("change engine");
    let output = sandbox.run();
    let message = text(&output.stderr);
    assert_eq!(output.status.code(), Some(1));
    assert!(
        message.contains("does not match its recorded SHA-256"),
        "{message}"
    );
    assert!(!sandbox.file("ran").exists());
}

#[test]
fn a_second_launcher_of_the_same_version_is_refused_while_the_first_runs() {
    let sandbox = Sandbox::new(
        "lock",
        "touch \"$SANDBOX/started\"\nwhile [ ! -f \"$SANDBOX/release\" ]; do :; done",
    );
    let mut first = sandbox.start();
    let started = sandbox.wait_for(&sandbox.file("started"));
    let second = sandbox.run();
    fs::write(sandbox.file("release"), "").expect("release the first engine");
    let first_status = first.wait().expect("wait for the first yckr");
    let message = text(&second.stderr);
    assert!(started);
    assert_eq!(second.status.code(), Some(1));
    assert!(
        message.contains("another yckr is already running this engine version"),
        "{message}"
    );
    assert!(first_status.success());
}

#[test]
fn the_lock_is_free_again_after_the_engine_ends() {
    let sandbox = Sandbox::new("unlock", "echo run >> \"$SANDBOX/runs\"");
    let first = sandbox.run();
    let second = sandbox.run();
    let runs = fs::read_to_string(sandbox.file("runs")).expect("engine runs");
    assert!(first.status.success());
    assert!(second.status.success());
    assert_eq!(runs.lines().count(), 2);
}

#[test]
fn the_lock_is_free_again_after_the_engine_is_killed() {
    let sandbox = Sandbox::new(
        "killed",
        "touch \"$SANDBOX/started\"\nwhile [ ! -f \"$SANDBOX/release\" ]; do :; done",
    );
    let mut first = sandbox.start();
    let started = sandbox.wait_for(&sandbox.file("started"));
    first.kill().expect("kill the first engine");
    let _ = first.wait();
    fs::write(sandbox.file("release"), "").expect("release");
    let second = sandbox.run();
    assert!(started);
    assert!(second.status.success(), "{}", text(&second.stderr));
}

fn version_flag_sandbox(name: &str) -> Sandbox {
    let sandbox = Sandbox::new(name, "echo \"flag $*\" > \"$SANDBOX/ran\"");
    sandbox.add_version("v0.0.0-env", "echo \"environment $*\" > \"$SANDBOX/ran\"");
    sandbox
}

#[test]
fn the_version_flag_selects_the_version_and_its_value_does_not_reach_the_engine() {
    let sandbox = version_flag_sandbox("flag-two-words");
    let output = sandbox.run_with(
        &["--kw", "--kw-version", Sandbox::VERSION, "build"],
        "v0.0.0-env",
    );
    let ran = fs::read_to_string(sandbox.file("ran")).expect("engine ran");
    assert!(output.status.success(), "{}", text(&output.stderr));
    assert_eq!(ran.trim(), "flag build");
}

#[test]
fn the_equals_form_of_the_version_flag_selects_the_version() {
    let sandbox = version_flag_sandbox("flag-equals");
    let flag = format!("--kw-version={}", Sandbox::VERSION);
    let output = sandbox.run_with(&["--kw", &flag, "build"], "v0.0.0-env");
    let ran = fs::read_to_string(sandbox.file("ran")).expect("engine ran");
    assert!(output.status.success(), "{}", text(&output.stderr));
    assert_eq!(ran.trim(), "flag build");
}

#[test]
fn the_version_flag_without_a_value_is_refused() {
    let sandbox = version_flag_sandbox("flag-empty");
    let output = sandbox.run_with(&["--kw", "--kw-version="], "v0.0.0-env");
    let message = text(&output.stderr);
    assert_eq!(output.status.code(), Some(2));
    assert!(message.contains("--kw-version needs a value"), "{message}");
    assert!(!sandbox.file("ran").exists());
}

#[test]
fn without_the_version_flag_the_environment_selects_the_version() {
    let sandbox = version_flag_sandbox("environment");
    let output = sandbox.run_with(&["--kw", "build"], "v0.0.0-env");
    let ran = fs::read_to_string(sandbox.file("ran")).expect("engine ran");
    assert!(output.status.success(), "{}", text(&output.stderr));
    assert_eq!(ran.trim(), "environment build");
}
