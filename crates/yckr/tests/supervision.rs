#![cfg(all(unix, feature = "test-product"))]

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::process::{Child, Command, Output, Stdio};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use sha2::{Digest, Sha256};

struct Sandbox {
    root: PathBuf,
}

impl Sandbox {
    const VERSION: &'static str = "0.0.0-test";
    const WAIT: Duration = Duration::from_secs(20);

    fn new(name: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|time| time.as_nanos())
            .unwrap_or_default();
        let root = std::env::temp_dir().join(format!(
            "yckr-supervision-{name}-{}-{nanos}",
            std::process::id()
        ));
        fs::create_dir_all(root.join(".git")).expect("project root mark");
        let sandbox = Self { root };
        sandbox.install("kw", "kwyckr");
        sandbox.install("k", "kyckr");
        sandbox
    }

    fn install(&self, flag: &str, name: &str) {
        let folder = self
            .root
            .join("cache")
            .join(flag)
            .join(Self::VERSION)
            .join(platform());
        fs::create_dir_all(&folder).expect("engine folder");
        let bytes = fs::read(env!("CARGO_BIN_EXE_yckr-test-product")).expect("test product");
        let engine = folder.join(name);
        fs::write(&engine, &bytes).expect("engine");
        fs::set_permissions(&engine, fs::Permissions::from_mode(0o755)).expect("engine mode");
        fs::write(
            folder.join(format!("{name}.sha256")),
            format!("{}\n", sha256(&bytes)),
        )
        .expect("engine record");
    }

    fn command(&self, flag: &str, name: &str, mode: &str, extra: &[&str]) -> Command {
        let version_flag = format!("--{flag}-version");
        let product_flag = format!("--{flag}");
        let mut arguments = vec![
            product_flag.as_str(),
            version_flag.as_str(),
            Self::VERSION,
            "serve",
        ];
        arguments.extend_from_slice(extra);
        let mut command = Command::new(env!("CARGO_BIN_EXE_yckr"));
        command
            .args(arguments)
            .current_dir(&self.root)
            .env("YCKR_CACHE_DIR", self.root.join("cache"))
            .env("SANDBOX", &self.root)
            .env("YCKR_TEST_NAME", name)
            .env("YCKR_TEST_MODE", mode)
            .env_remove("YCKR_RELEASE_BASE")
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        command
    }

    fn start(&self, flag: &str, name: &str, mode: &str, extra: &[&str]) -> Child {
        self.command(flag, name, mode, extra)
            .spawn()
            .expect("start yckr")
    }

    fn run(&self, flag: &str, name: &str, mode: &str) -> Output {
        self.command(flag, name, mode, &[])
            .output()
            .expect("run yckr")
    }

    fn file(&self, name: &str) -> PathBuf {
        self.root.join(name)
    }

    fn text(&self, name: &str) -> String {
        fs::read_to_string(self.file(name)).unwrap_or_default()
    }

    fn wait_for(&self, ready: impl Fn(&Self) -> bool) -> bool {
        let start = Instant::now();
        while start.elapsed() < Self::WAIT {
            if ready(self) {
                return true;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        false
    }

    fn stop(child: Child) -> Output {
        let status = Command::new("kill")
            .args(["-TERM", &child.id().to_string()])
            .status()
            .expect("send TERM");
        assert!(status.success());
        child.wait_with_output().expect("wait for yckr")
    }
}

impl Drop for Sandbox {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.root);
    }
}

fn sha256(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}

fn platform() -> String {
    let arch = match std::env::consts::ARCH {
        "aarch64" => "arm64",
        "x86_64" => "x64",
        other => other,
    };
    format!("{}-{arch}", std::env::consts::OS)
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn a_supervised_product_prints_its_link_line_and_stops_within_one_grace() {
    let sandbox = Sandbox::new("link");
    let child = sandbox.start("kw", "kwyckr", "serve", &[]);
    assert!(sandbox.wait_for(|sandbox| sandbox.file("ready").exists()));
    std::thread::sleep(Duration::from_millis(300));
    let output = Sandbox::stop(child);
    let message = text(&output.stderr);
    assert_eq!(output.status.code(), Some(0), "{message}");
    assert!(
        message.contains("yckr: running kwyckr 0.0.0-test (sha256 "),
        "{message}"
    );
    assert!(
        message.contains("yckr: kwyckr 0.0.0-test (abc1234) ready at 127.0.0.1:41234"),
        "{message}"
    );
    assert!(sandbox.file("stopped").exists());
}

#[test]
fn the_launcher_welcomes_a_product_with_the_right_token() {
    let sandbox = Sandbox::new("welcome");
    let child = sandbox.start("kw", "kwyckr", "serve", &[]);
    assert!(sandbox.wait_for(|sandbox| sandbox.file("ready").exists()));
    let _ = Sandbox::stop(child);
    assert!(
        sandbox.text("answer").contains("\"kind\":\"ready\""),
        "{}",
        sandbox.text("answer")
    );
}

#[test]
fn quiet_hides_the_routine_lines() {
    let sandbox = Sandbox::new("quiet");
    let child = sandbox.start("kw", "kwyckr", "serve", &["--quiet"]);
    assert!(sandbox.wait_for(|sandbox| sandbox.file("ready").exists()));
    std::thread::sleep(Duration::from_millis(300));
    let output = Sandbox::stop(child);
    let message = text(&output.stderr);
    assert!(!message.contains("ready at"), "{message}");
    assert!(!message.contains("yckr: running"), "{message}");
    assert!(!sandbox.text("runs").contains("--quiet"));
}

#[test]
fn a_silent_product_is_reported_once() {
    let sandbox = Sandbox::new("silent");
    let child = sandbox.start("kw", "kwyckr", "silent", &[]);
    assert!(sandbox.wait_for(|sandbox| sandbox.file("ready").exists()));
    std::thread::sleep(Duration::from_millis(7_500));
    let output = Sandbox::stop(child);
    let message = text(&output.stderr);
    assert_eq!(
        message
            .matches("yckr: kwyckr is not answering status")
            .count(),
        1,
        "{message}"
    );
}

#[test]
fn a_crashed_backend_restarts_on_the_same_port_after_the_printed_wait() {
    let sandbox = Sandbox::new("restart");
    let child = sandbox.start("k", "kyckr", "crash", &[]);
    assert!(sandbox.wait_for(|sandbox| sandbox.text("runs").lines().count() >= 2));
    let output = Sandbox::stop(child);
    let message = text(&output.stderr);
    let runs = sandbox.text("runs");
    let second = runs.lines().nth(1).unwrap_or_default();
    assert!(
        message.contains("yckr: kyckr exited (exit 3), retry in 0.5 s"),
        "{message}"
    );
    assert!(second.contains("--port 41234"), "{runs}");
}

#[test]
fn a_product_that_ends_well_ends_the_launcher_with_its_code() {
    let sandbox = Sandbox::new("finish");
    let output = sandbox.run("kw", "kwyckr", "finish");
    assert_eq!(output.status.code(), Some(0), "{}", text(&output.stderr));
    assert_eq!(sandbox.text("runs").lines().count(), 1);
}

#[test]
fn a_product_that_never_got_ready_is_not_restarted() {
    let sandbox = Sandbox::new("never-ready");
    let output = sandbox.run("kw", "kwyckr", "exit-before-ready");
    assert_eq!(output.status.code(), Some(5), "{}", text(&output.stderr));
    assert_eq!(sandbox.text("runs").lines().count(), 1);
}

#[test]
fn a_wrong_token_gets_bad_token() {
    let sandbox = Sandbox::new("bad-token");
    let output = sandbox.run("kw", "kwyckr", "wrong-token");
    let answer = sandbox.text("answer");
    assert_eq!(output.status.code(), Some(4), "{}", text(&output.stderr));
    assert!(answer.contains("\"code\":\"bad_token\""), "{answer}");
}

#[test]
fn the_token_is_never_on_the_command_line_in_the_environment_or_in_the_output() {
    let sandbox = Sandbox::new("secrecy");
    let child = sandbox.start("kw", "kwyckr", "serve", &[]);
    assert!(sandbox.wait_for(|sandbox| sandbox.file("ready").exists()));
    let output = Sandbox::stop(child);
    let token = sandbox.text("token-for-test");
    let secrecy = sandbox.text("secrecy");
    assert_eq!(
        secrecy.trim(),
        "token_form=true arguments=false environment=false"
    );
    assert!(!text(&output.stderr).contains(token.trim()));
    assert!(!text(&output.stdout).contains(token.trim()));
}

#[test]
fn the_product_gets_the_control_address_and_not_the_launcher_flags() {
    let sandbox = Sandbox::new("arguments");
    let child = sandbox.start("kw", "kwyckr", "serve", &[]);
    assert!(sandbox.wait_for(|sandbox| sandbox.file("ready").exists()));
    let _ = Sandbox::stop(child);
    let runs = sandbox.text("runs");
    assert!(runs.starts_with("serve --control 127.0.0.1:"), "{runs}");
    assert!(!runs.contains("--kw"), "{runs}");
}

#[test]
fn a_short_command_still_replaces_the_launcher_after_the_version_line() {
    let sandbox = Sandbox::new("short");
    let output = Command::new(env!("CARGO_BIN_EXE_yckr"))
        .args(["--kw", "--kw-version", Sandbox::VERSION, "build"])
        .current_dir(&sandbox.root)
        .env("YCKR_CACHE_DIR", sandbox.root.join("cache"))
        .env("SANDBOX", &sandbox.root)
        .env("YCKR_TEST_MODE", "exit-before-ready")
        .env_remove("YCKR_RELEASE_BASE")
        .output()
        .expect("run yckr");
    let message = text(&output.stderr);
    assert_eq!(output.status.code(), Some(5));
    assert!(
        message.contains("yckr: running kwyckr 0.0.0-test (sha256 "),
        "{message}"
    );
    assert!(!sandbox.text("runs").contains("--control"));
}

#[test]
fn the_engine_lock_does_not_stop_a_second_launcher_of_the_same_version() {
    let sandbox = Sandbox::new("two");
    let first = sandbox.start("kw", "kwyckr", "serve", &[]);
    assert!(sandbox.wait_for(|sandbox| sandbox.file("ready").exists()));
    let second = sandbox.start("kw", "kwyckr", "serve", &[]);
    assert!(sandbox.wait_for(|sandbox| sandbox.text("ready").lines().count() >= 2));
    let first_output = Sandbox::stop(first);
    let second_output = Sandbox::stop(second);
    assert_eq!(first_output.status.code(), Some(0));
    assert_eq!(second_output.status.code(), Some(0));
}
