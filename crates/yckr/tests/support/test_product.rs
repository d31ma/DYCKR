use std::env;
use std::fs;
use std::io::{BufRead, BufReader, Write};
use std::net::TcpStream;
use std::path::PathBuf;
use std::process::exit;
use std::thread;
use std::time::Duration;

use serde_json::{Value, json};

#[path = "engine_script.rs"]
mod engine_script;

use engine_script::EngineScript;

struct TestProduct {
    name: String,
    mode: String,
    sandbox: PathBuf,
    arguments: Vec<String>,
}

impl TestProduct {
    const WRONG_TOKEN: &'static str = "fixture_token_that_is_wrong_000000000000000";
    const DEFAULT_PORT: &'static str = "41234";
    const UNTIL_RELEASE: &'static str = "-until-release";
    const RELEASE_POLL: Duration = Duration::from_millis(50);
    const RELEASE_BOUND: Duration = Duration::from_secs(60);
    const RELEASE_TIMED_OUT: i32 = 98;

    fn from_environment() -> Self {
        let name = Self::own_name();
        let mode = env::var(format!("YCKR_TEST_MODE_{}", name.to_uppercase()))
            .or_else(|_| env::var("YCKR_TEST_MODE"))
            .unwrap_or_else(|_| String::from("serve"));
        Self {
            name,
            mode,
            sandbox: PathBuf::from(env::var("SANDBOX").unwrap_or_default()),
            arguments: env::args().skip(1).collect(),
        }
    }

    fn own_name() -> String {
        env::args()
            .next()
            .and_then(|path| {
                PathBuf::from(path)
                    .file_stem()
                    .map(|name| name.to_string_lossy().into_owned())
            })
            .filter(|name| name == "kwyckr" || name == "kyckr")
            .or_else(|| env::var("YCKR_TEST_NAME").ok())
            .unwrap_or_else(|| String::from("kwyckr"))
    }

    fn run_short_command(&self) {
        let command = self.arguments.first().cloned().unwrap_or_default();
        if command != "test" && command != "doctor" {
            return;
        }
        self.record("order", &format!("{} {command}", self.name));
        let code = env::var(format!("YCKR_TEST_EXIT_{}", self.name.to_uppercase()))
            .ok()
            .and_then(|code| code.parse().ok())
            .unwrap_or(0);
        exit(code);
    }

    fn record(&self, file: &str, text: &str) {
        let path = self.sandbox.join(file);
        let mut existing = fs::read_to_string(&path).unwrap_or_default();
        existing.push_str(text);
        existing.push('\n');
        let _ = fs::write(path, existing);
    }

    fn value_after(&self, flag: &str) -> Option<String> {
        let index = self
            .arguments
            .iter()
            .position(|argument| argument == flag)?;
        self.arguments.get(index + 1).cloned()
    }

    fn address(&self) -> String {
        let port = self
            .value_after("--port")
            .unwrap_or_else(|| String::from(Self::DEFAULT_PORT));
        format!("127.0.0.1:{port}")
    }

    fn send(stream: &mut TcpStream, value: &Value) {
        let _ = stream.write_all(format!("{value}\n").as_bytes());
    }

    fn hello(&self, token: &str) -> Value {
        json!({
            "protocol_version": 1, "kind": "hello", "supported_versions": [1],
            "product": { "name": self.name, "version": "0.0.0-test", "commit": "abc1234" },
            "pid": std::process::id(), "token": token
        })
    }

    fn event(state: &str, address: Option<&str>) -> Value {
        let mut event = json!({ "protocol_version": 1, "kind": "event", "state": state });
        if let Some(address) = address {
            event["address"] = json!(address);
        }
        event
    }

    fn status(&self, request_id: &str) -> Value {
        json!({
            "protocol_version": 1, "kind": "response", "request_id": request_id,
            "output": {
                "product": self.name, "version": "0.0.0-test", "state": "serving",
                "since_ms": 10, "address": self.address()
            }
        })
    }

    fn run(&self) {
        self.run_short_command();
        self.record("runs", &self.arguments.join(" "));
        self.record("order", &format!("{} start", self.name));
        if self.mode == "exit-before-ready" {
            exit(5);
        }
        if self.mode == "sleep-then-exit" {
            self.exit_after_the_token_arrived();
        }
        let token = Self::read_token();
        self.check_secrecy_rules(&token);
        let control = self.value_after("--control").unwrap_or_default();
        let Ok(mut stream) = TcpStream::connect(&control) else {
            exit(6);
        };
        self.say_hello(&mut stream, &token);
        let mut reader = BufReader::new(stream.try_clone().unwrap_or_else(|_| exit(7)));
        self.record("answer", &Self::read_line(&mut reader));
        self.after_ready(&mut stream, &mut reader);
    }

    fn exit_after_the_token_arrived(&self) {
        thread::sleep(Duration::from_millis(300));
        let token = Self::read_token();
        if !token.is_empty() {
            self.record("order", &format!("{} token-received", self.name));
        }
        exit(5);
    }

    fn check_secrecy_rules(&self, token: &str) {
        let in_arguments = self
            .arguments
            .iter()
            .any(|argument| argument.contains(token));
        let in_environment = env::vars().any(|(_, value)| value.contains(token));
        let token_form = token.len() == 43;
        self.record(
            "secrecy",
            &format!(
                "token_form={token_form} arguments={in_arguments} environment={in_environment}"
            ),
        );
    }

    fn read_token() -> String {
        let mut line = String::new();
        let _ = std::io::stdin().read_line(&mut line);
        line.trim_end().to_owned()
    }

    fn say_hello(&self, stream: &mut TcpStream, token: &str) {
        let _ = fs::write(self.sandbox.join("token-for-test"), token);
        let sent = if self.mode == "wrong-token" {
            Self::WRONG_TOKEN
        } else {
            token
        };
        Self::send(stream, &self.hello(sent));
    }

    fn read_line(reader: &mut BufReader<TcpStream>) -> String {
        let mut line = String::new();
        let _ = reader.read_line(&mut line);
        line.trim_end().to_owned()
    }

    fn after_ready(&self, stream: &mut TcpStream, reader: &mut BufReader<TcpStream>) {
        if self.mode == "wrong-token" {
            exit(4);
        }
        Self::send(stream, &Self::event("starting", None));
        Self::send(stream, &Self::event("ready", Some(&self.address())));
        self.record("ready", "");
        self.record(&format!("ready-{}", self.name), "");
        self.record("order", &format!("{} ready", self.name));
        self.watch_stdin();
        self.follow_mode(stream, reader);
    }

    fn watch_stdin(&self) {
        let sandbox = self.sandbox.clone();
        thread::spawn(move || {
            let mut rest = String::new();
            while std::io::stdin().read_line(&mut rest).unwrap_or(0) > 0 {}
            let _ = fs::write(sandbox.join("stdin-closed"), "");
        });
    }

    fn follow_mode(&self, stream: &mut TcpStream, reader: &mut BufReader<TcpStream>) {
        if self.mode.ends_with(Self::UNTIL_RELEASE) {
            self.stop_when_released(stream);
        }
        match self.base_mode() {
            "crash" => Self::end_after(Duration::from_millis(300), 3),
            "finish" => Self::end_after(Duration::from_millis(300), 0),
            "fail-after-ready" => Self::end_after(Duration::from_millis(300), 9),
            _ => self.serve(stream, reader),
        }
    }

    fn base_mode(&self) -> &str {
        self.mode
            .strip_suffix(Self::UNTIL_RELEASE)
            .unwrap_or(&self.mode)
    }

    fn end_after(wait: Duration, code: i32) {
        thread::sleep(wait);
        exit(code);
    }

    fn serve(&self, stream: &mut TcpStream, reader: &mut BufReader<TcpStream>) {
        loop {
            let line = Self::read_line(reader);
            let message: Value = serde_json::from_str(&line).unwrap_or(Value::Null);
            self.answer(stream, &message);
        }
    }

    fn answer(&self, stream: &mut TcpStream, message: &Value) {
        match message["kind"].as_str() {
            Some("request") => self.answer_status(stream, message),
            Some("shutdown") => self.stop(stream),
            None => exit(0),
            _ => {}
        }
    }

    fn answer_status(&self, stream: &mut TcpStream, message: &Value) {
        if self.base_mode() == "silent" {
            return;
        }
        let request_id = message["request_id"].as_str().unwrap_or_default();
        Self::send(stream, &self.status(request_id));
    }

    fn stop(&self, stream: &mut TcpStream) {
        Self::send(stream, &Self::event("stopping", None));
        self.record("stopped", "");
        self.record(&format!("stopped-{}", self.name), "");
        exit(0);
    }

    fn stop_when_released(&self, stream: &TcpStream) {
        let product = Self {
            name: self.name.clone(),
            mode: self.mode.clone(),
            sandbox: self.sandbox.clone(),
            arguments: self.arguments.clone(),
        };
        let Ok(mut events) = stream.try_clone() else {
            exit(7);
        };
        thread::spawn(move || {
            let release = product.sandbox.join("release");
            let begun = std::time::Instant::now();
            while begun.elapsed() < Self::RELEASE_BOUND {
                if release.exists() {
                    product.stop(&mut events);
                }
                thread::sleep(Self::RELEASE_POLL);
            }
            exit(Self::RELEASE_TIMED_OUT);
        });
    }
}

fn run_engine_script() {
    let Some(script) = env::current_exe()
        .ok()
        .and_then(|program| EngineScript::beside(&program))
    else {
        return;
    };
    let text = fs::read_to_string(script).unwrap_or_default();
    let sandbox = PathBuf::from(env::var("SANDBOX").unwrap_or_default());
    let engine = EngineScript::new(sandbox, env::args().skip(1).collect());
    exit(engine.run(&text));
}

#[cfg(windows)]
fn watch_console_break() {
    let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    else {
        return;
    };
    let registered = {
        let _entered = runtime.enter();
        tokio::signal::windows::ctrl_break()
    };
    let Ok(mut events) = registered else {
        return;
    };
    let sandbox = PathBuf::from(env::var("SANDBOX").unwrap_or_default());
    thread::spawn(move || {
        runtime.block_on(async move {
            while events.recv().await.is_some() {
                let _ = fs::write(sandbox.join("ctrl-break"), "");
            }
        });
    });
}

fn main() {
    run_engine_script();
    #[cfg(windows)]
    watch_console_break();
    TestProduct::from_environment().run();
}
