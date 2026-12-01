#![cfg(feature = "test-product")]

#[path = "support/engine_cache.rs"]
mod engine_cache;

use std::path::PathBuf;
use std::process::{Command, Output, Stdio};

use engine_cache::EngineCache;

struct AnyOsSandbox {
    root: PathBuf,
}

impl AnyOsSandbox {
    fn new(label: &str) -> Self {
        let root = EngineCache::project_root(&format!("any-os-{label}"));
        EngineCache::install(&root, "kw", "kwyckr");
        EngineCache::install(&root, "k", "kyckr");
        Self { root }
    }

    fn serve(&self, flag: &str, name: &str, mode: &str) -> Output {
        Command::new(env!("CARGO_BIN_EXE_yckr"))
            .arg(format!("--{flag}"))
            .arg(format!("--{flag}-version"))
            .arg(EngineCache::VERSION)
            .arg("serve")
            .current_dir(&self.root)
            .env("YCKR_CACHE_DIR", self.root.join("cache"))
            .env("SANDBOX", &self.root)
            .env("YCKR_TEST_NAME", name)
            .env("YCKR_TEST_MODE", mode)
            .env_remove("YCKR_RELEASE_BASE")
            .stdin(Stdio::null())
            .output()
            .expect("run yckr")
    }

    fn text(&self, file: &str) -> String {
        std::fs::read_to_string(self.root.join(file)).unwrap_or_default()
    }
}

impl Drop for AnyOsSandbox {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

#[test]
fn on_any_os_a_product_that_ends_after_the_token_was_written_gives_its_own_code() {
    let sandbox = AnyOsSandbox::new("sleep-then-exit");
    let output = sandbox.serve("k", "kyckr", "sleep-then-exit");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(5), "{stderr}");
    assert_eq!(sandbox.text("order"), "kyckr start\nkyckr token-received\n");
    assert_eq!(sandbox.text("runs").lines().count(), 1);
}

#[test]
fn on_any_os_a_product_that_exits_before_it_takes_the_token_gives_its_own_code() {
    let sandbox = AnyOsSandbox::new("exit-before-ready");
    let output = sandbox.serve("kw", "kwyckr", "exit-before-ready");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(output.status.code(), Some(5), "{stderr}");
    assert_eq!(sandbox.text("runs").lines().count(), 1);
}
