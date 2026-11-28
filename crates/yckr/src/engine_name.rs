use std::env;

pub struct EngineName;

impl EngineName {
    const WINDOWS: &'static str = "windows";
    const WINDOWS_SUFFIX: &'static str = ".exe";

    pub fn asset(engine: &str, os: &str, arch: &str) -> String {
        format!("{engine}-{}{}", Self::platform(os, arch), Self::suffix(os))
    }

    pub fn cached(engine: &str, os: &str) -> String {
        format!("{engine}{}", Self::suffix(os))
    }

    pub fn platform(os: &str, arch: &str) -> String {
        format!("{os}-{}", Self::arch(arch))
    }

    pub fn this_asset(engine: &str) -> String {
        Self::asset(engine, env::consts::OS, env::consts::ARCH)
    }

    pub fn this_cached(engine: &str) -> String {
        Self::cached(engine, env::consts::OS)
    }

    fn arch(arch: &str) -> &str {
        match arch {
            "aarch64" => "arm64",
            "x86_64" => "x64",
            other => other,
        }
    }

    fn suffix(os: &str) -> &'static str {
        if os == Self::WINDOWS {
            Self::WINDOWS_SUFFIX
        } else {
            ""
        }
    }
}

#[cfg(test)]
mod tests {
    use super::EngineName;

    #[test]
    fn macos_on_apple_silicon_uses_arm64() {
        assert_eq!(
            EngineName::asset("byckr", "macos", "aarch64"),
            "byckr-macos-arm64"
        );
    }

    #[test]
    fn macos_on_intel_uses_x64() {
        assert_eq!(
            EngineName::asset("byckr", "macos", "x86_64"),
            "byckr-macos-x64"
        );
    }

    #[test]
    fn linux_on_intel_uses_x64() {
        assert_eq!(
            EngineName::asset("byckr", "linux", "x86_64"),
            "byckr-linux-x64"
        );
    }

    #[test]
    fn linux_on_arm_uses_arm64() {
        assert_eq!(
            EngineName::asset("byckr", "linux", "aarch64"),
            "byckr-linux-arm64"
        );
    }

    #[test]
    fn windows_on_intel_uses_x64_and_exe() {
        assert_eq!(
            EngineName::asset("byckr", "windows", "x86_64"),
            "byckr-windows-x64.exe"
        );
    }

    #[test]
    fn windows_on_arm_uses_arm64_and_exe() {
        assert_eq!(
            EngineName::asset("byckr", "windows", "aarch64"),
            "byckr-windows-arm64.exe"
        );
    }

    #[test]
    fn the_cached_file_has_exe_only_on_windows() {
        assert_eq!(EngineName::cached("byckr", "windows"), "byckr.exe");
        assert_eq!(EngineName::cached("byckr", "linux"), "byckr");
        assert_eq!(EngineName::cached("byckr", "macos"), "byckr");
    }

    #[test]
    fn another_architecture_keeps_its_rust_name() {
        assert_eq!(
            EngineName::asset("kwyckr", "linux", "riscv64"),
            "kwyckr-linux-riscv64"
        );
    }
}
