//! yckr — the Vyckr bootstrap dispatcher.
//!
//! `yckr --kw|--k|--b [--<flag>-version <v>] <args…>` resolves a product engine,
//! downloads and SHA-256-verifies it from its GitHub release (caching it), then
//! delegates the remaining arguments to it. It owns no product code.

mod engine_checksum;
mod engine_lock;
mod engine_start;
mod launch_arguments;

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use engine_checksum::EngineChecksum;
use engine_lock::EngineLock;
use engine_start::EngineStart;
use launch_arguments::LaunchArguments;

const GITHUB: &str = "https://github.com/d31ma";

struct Product {
    flag: &'static str,
    repo: &'static str,
    engine: &'static str,
}

const PRODUCTS: [Product; 3] = [
    Product {
        flag: "kw",
        repo: "KWYCKR",
        engine: "kwyckr",
    },
    Product {
        flag: "k",
        repo: "KYCKR",
        engine: "kyckr",
    },
    Product {
        flag: "b",
        repo: "BYCKR",
        engine: "byckr",
    },
];

fn main() -> ExitCode {
    let args: Vec<String> = env::args().skip(1).collect();
    let Some(product) = PRODUCTS
        .iter()
        .find(|p| args.iter().any(|a| a == &format!("--{}", p.flag)))
    else {
        eprintln!("usage: yckr --kw|--k|--b [--<flag>-version <version>] <args…>");
        return ExitCode::from(2);
    };

    let arguments = match LaunchArguments::parse(&args, product.flag) {
        Ok(parsed) => parsed,
        Err(e) => {
            eprintln!("yckr: {e}");
            return ExitCode::from(2);
        }
    };
    let version = requested_version(arguments.version, product);
    let version = match resolve_version(product, &version) {
        Ok(v) => v,
        Err(e) => {
            eprintln!("yckr: {e}");
            return ExitCode::from(1);
        }
    };
    let (lock, bin) = match locked_engine(product, &version) {
        Ok(found) => found,
        Err(e) => {
            eprintln!("yckr: {e}");
            return ExitCode::from(1);
        }
    };

    EngineStart::run(&bin, arguments.rest, &lock)
}

fn locked_engine(product: &Product, version: &str) -> Result<(EngineLock, PathBuf), String> {
    let dir = cache_dir(product, version);
    fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let lock = EngineLock::take(&dir)?;
    let bin = engine_binary(product, version)?;
    EngineChecksum::verify(&bin)?;
    Ok((lock, bin))
}

fn requested_version(from_flag: Option<String>, product: &Product) -> String {
    let env_key = format!("YCKR_{}_VERSION", product.flag.to_uppercase());
    from_flag.unwrap_or_else(|| env::var(env_key).unwrap_or_else(|_| "latest".into()))
}

fn resolve_version(product: &Product, requested: &str) -> Result<String, String> {
    if requested == "latest" {
        let url = format!("{GITHUB}/{}/releases/latest", product.repo);
        let response = ureq::get(&url).call().map_err(|e| format!("{url}: {e}"))?;
        let body = response
            .into_body()
            .read_to_string()
            .map_err(|e| e.to_string())?;
        let value: serde_json::Value = serde_json::from_str(&body).map_err(|e| e.to_string())?;
        value["tag_name"]
            .as_str()
            .map(str::to_owned)
            .ok_or_else(|| format!("{url}: no tag_name"))
    } else {
        Ok(requested.to_owned())
    }
}

fn engine_binary(product: &Product, version: &str) -> Result<PathBuf, String> {
    let dir = cache_dir(product, version);
    let bin = dir.join(product.engine);
    if EngineChecksum::is_recorded(&bin) {
        return Ok(bin);
    }
    let tag = version.trim_start_matches('v');
    let target = platform_target();
    let asset = format!("{}-{target}", product.engine);
    let base = format!("{GITHUB}/{}/releases/download/{tag}", product.repo);
    let body = download(&format!("{base}/{asset}"))?;
    let expected = String::from_utf8(download(&format!("{base}/{asset}.sha256"))?)
        .map_err(|e| e.to_string())?;
    let expected = expected.trim();
    let actual = EngineChecksum::of_bytes(&body);
    if actual != expected {
        return Err(format!(
            "{asset}: SHA-256 mismatch (expected {expected}, got {actual})"
        ));
    }
    let partial = dir.join(format!(".{}.partial", product.engine));
    fs::write(&partial, &body).map_err(|e| format!("{}: {e}", partial.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(&partial, fs::Permissions::from_mode(0o755));
    }
    fs::rename(&partial, &bin).map_err(|e| format!("{}: {e}", bin.display()))?;
    let record = EngineChecksum::record_path(&bin);
    fs::write(&record, format!("{actual}\n")).map_err(|e| format!("{}: {e}", record.display()))?;
    Ok(bin)
}

fn download(url: &str) -> Result<Vec<u8>, String> {
    let response = ureq::get(url).call().map_err(|e| format!("{url}: {e}"))?;
    response
        .into_body()
        .read_to_vec()
        .map_err(|e| format!("{url}: {e}"))
}

fn cache_dir(product: &Product, version: &str) -> PathBuf {
    let root = env::var("YCKR_CACHE_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| home_cache());
    root.join(product.flag).join(version)
}

fn home_cache() -> PathBuf {
    if let Ok(dir) = env::var("XDG_CACHE_HOME") {
        return PathBuf::from(dir).join("yckr");
    }
    if let Ok(home) = env::var("HOME") {
        return Path::new(&home).join("Library/Caches/yckr");
    }
    PathBuf::from(".yckr")
}

fn platform_target() -> String {
    let os = env::consts::OS;
    let arch = match env::consts::ARCH {
        "aarch64" => "arm64",
        "x86_64" => "x86_64",
        other => other,
    };
    format!("{os}-{arch}")
}
