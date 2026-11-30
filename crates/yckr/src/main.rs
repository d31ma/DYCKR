//! yckr — the Vyckr bootstrap dispatcher.
//!
//! `yckr --kw|--k|--b [--<flag>-version <v>] [--quiet] <args…>` picks a product engine
//! version (from the flag or the project's yckr.lock), downloads and
//! SHA-256-verifies it from its GitHub release when it is not cached, then runs it
//! with the remaining arguments. Long-running commands (`--kw serve|dev|preview|start`,
//! `--k serve`) stay supervised by yckr through api/launcher-protocol/v1; every other
//! command replaces yckr with the engine. It owns no product code.

mod control_connection;
mod control_message;
mod control_token;
mod engine_checksum;
mod engine_download;
mod engine_lock;
mod engine_name;
mod engine_start;
mod engine_version;
mod launch_arguments;
mod pin_file;
mod product_exit;
mod product_process;
mod restart_policy;
mod run_end;
mod status_lines;
mod status_poll;
mod stop_signal;
mod supervised_product;
mod supervision;
mod supervisor;
mod version_line;

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use engine_checksum::EngineChecksum;
use engine_download::EngineDownload;
use engine_lock::EngineLock;
use engine_name::EngineName;
use engine_start::EngineStart;
use engine_version::EngineVersion;
use launch_arguments::LaunchArguments;
use pin_file::PinFile;
use supervised_product::SupervisedProduct;
use supervision::Supervision;
use supervisor::Supervisor;
use version_line::VersionLine;

struct Product {
    flag: &'static str,
    repo: &'static str,
    engine: &'static str,
}

struct Choice {
    version: String,
    pinned_checksum: Option<String>,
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
        return launcher_only(&args);
    };

    let arguments = match LaunchArguments::parse(&args, product.flag) {
        Ok(parsed) => parsed,
        Err(e) => {
            eprintln!("yckr: {e}");
            return ExitCode::from(2);
        }
    };
    let choice = match choose_version(product, arguments.version.as_deref()) {
        Ok(choice) => choice,
        Err(e) => {
            eprintln!("yckr: {e}");
            return ExitCode::from(2);
        }
    };
    let pinned = choice.pinned_checksum.as_deref();
    if let Err(e) = EngineDownload::require_pin_for_other_host(product.flag, product.engine, pinned)
    {
        eprintln!("yckr: {e}");
        return ExitCode::from(2);
    }
    let bin = match checked_engine(product, &choice) {
        Ok(found) => found,
        Err(e) => {
            eprintln!("yckr: {e}");
            return ExitCode::from(1);
        }
    };
    let checksum = recorded_checksum(&bin);

    if Supervision::applies(product.flag, arguments.command()) {
        return Supervisor::run(SupervisedProduct {
            name: product.engine,
            binary: bin,
            arguments: arguments.rest,
            version: choice.version,
            checksum,
            quiet: arguments.quiet,
        });
    }
    if !arguments.quiet {
        eprintln!(
            "{}",
            VersionLine::text(product.engine, &choice.version, &checksum, &bin)
        );
    }
    EngineStart::run(&bin, arguments.rest)
}

fn launcher_only(args: &[String]) -> ExitCode {
    let asks_version = matches!(args, [only] if only == "--version" || only == "-v");
    if asks_version {
        println!("yckr {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    eprintln!("usage: yckr --kw|--k|--b [--<flag>-version <version>] [--quiet] <args…>");
    eprintln!("       yckr --version");
    ExitCode::from(2)
}

fn choose_version(product: &Product, from_flag: Option<&str>) -> Result<Choice, String> {
    if let Some(flagged) = from_flag {
        return Ok(Choice {
            version: EngineVersion::normalize(flagged)?,
            pinned_checksum: None,
        });
    }
    let start = env::current_dir().map_err(|e| format!("cannot read the current folder: {e}"))?;
    let search = PinFile::search(&start);
    let Some(path) = search.file else {
        return Err(missing_version(product, None, &search.looked_in));
    };
    let flags: Vec<&str> = PRODUCTS.iter().map(|p| p.flag).collect();
    let pin = PinFile::read(&path, &flags)?;
    let Some(version) = pin.version_for(product.flag) else {
        return Err(missing_version(product, Some(&pin.path), &search.looked_in));
    };
    let platform = EngineName::platform(env::consts::OS, env::consts::ARCH);
    Ok(Choice {
        version: version.to_owned(),
        pinned_checksum: pin.checksum_for(product.flag, &platform).map(str::to_owned),
    })
}

fn missing_version(product: &Product, pin: Option<&Path>, looked_in: &[PathBuf]) -> String {
    let folders: Vec<String> = looked_in.iter().map(|f| f.display().to_string()).collect();
    let found = pin.map_or_else(
        || {
            format!(
                "yckr looked for {} in: {}",
                PinFile::FILE_NAME,
                folders.join(", ")
            )
        },
        |path| {
            format!(
                "{} has no {} line in [engines]",
                path.display(),
                product.flag
            )
        },
    );
    format!(
        "no {} engine version for this start. Give one with --{}-version <version>, or pin it in {} ([engines] {} = \"<version>\"). {found}",
        product.repo,
        product.flag,
        PinFile::FILE_NAME,
        product.flag
    )
}

fn checked_engine(product: &Product, choice: &Choice) -> Result<PathBuf, String> {
    let dir = cache_dir(product, &choice.version);
    fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let _lock = EngineLock::take(&dir)?;
    let bin = engine_binary(product, choice, &dir)?;
    EngineChecksum::verify(&bin)?;
    if let Some(pinned) = &choice.pinned_checksum {
        EngineChecksum::verify_pinned(&bin, pinned)?;
    }
    Ok(bin)
}

fn recorded_checksum(bin: &Path) -> String {
    fs::read_to_string(EngineChecksum::record_path(bin))
        .map(|text| text.trim().to_owned())
        .unwrap_or_default()
}

fn engine_binary(product: &Product, choice: &Choice, dir: &Path) -> Result<PathBuf, String> {
    let cached = EngineName::this_cached(product.engine);
    let bin = dir.join(&cached);
    if EngineChecksum::is_recorded(&bin) {
        return Ok(bin);
    }
    let asset = EngineName::this_asset(product.engine);
    let download = EngineDownload {
        repo: product.repo,
        flag: product.flag,
        engine: product.engine,
        version: &choice.version,
        asset: &asset,
        pinned_checksum: choice.pinned_checksum.as_deref(),
    };
    download.install(&bin, &dir.join(format!(".{cached}.partial")))?;
    Ok(bin)
}

fn cache_dir(product: &Product, version: &str) -> PathBuf {
    let root = env::var("YCKR_CACHE_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| home_cache());
    root.join(product.flag)
        .join(version)
        .join(EngineName::platform(env::consts::OS, env::consts::ARCH))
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
