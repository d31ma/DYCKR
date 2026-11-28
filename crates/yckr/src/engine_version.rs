pub struct EngineVersion;

impl EngineVersion {
    const MAX_LENGTH: usize = 64;
    const LATEST: &'static str = "latest";

    pub fn normalize(raw: &str) -> Result<String, String> {
        let version = raw.strip_prefix('v').unwrap_or(raw);
        if version.eq_ignore_ascii_case(Self::LATEST) {
            return Err(format!(
                "\"{raw}\" is not a version; name one, for example 26.48.01"
            ));
        }
        if !Self::is_valid(version) {
            return Err(format!(
                "\"{raw}\" is not a valid version (1 to 64 characters: letters, digits, '.', '+', '-')"
            ));
        }
        Ok(version.to_owned())
    }

    fn is_valid(version: &str) -> bool {
        (1..=Self::MAX_LENGTH).contains(&version.len())
            && version
                .bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'.' | b'+' | b'-'))
    }
}

#[cfg(test)]
mod tests {
    use super::EngineVersion;

    #[test]
    fn a_leading_v_is_removed() {
        assert_eq!(
            EngineVersion::normalize("v26.48.01"),
            Ok("26.48.01".to_owned())
        );
    }

    #[test]
    fn a_plain_version_is_kept() {
        assert_eq!(
            EngineVersion::normalize("26.48.01-1"),
            Ok("26.48.01-1".to_owned())
        );
    }

    #[test]
    fn latest_is_refused() {
        assert!(EngineVersion::normalize("latest").is_err());
    }

    #[test]
    fn a_path_is_refused() {
        assert!(EngineVersion::normalize("../26.48.01").is_err());
    }

    #[test]
    fn an_empty_version_is_refused() {
        assert!(EngineVersion::normalize("v").is_err());
    }
}
