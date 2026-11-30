use crate::backend_secret::BackendSecret;
use crate::private_file::PrivateFile;
use crate::rendezvous_folder::RendezvousFolder;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::io;
use std::time::{SystemTime, UNIX_EPOCH};
use tachyon_contracts::{ProductIdentity, ProductName};

#[derive(Clone, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BackendRecord {
    pub protocol_version: u16,
    pub product: ProductName,
    pub version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    pub pid: u32,
    pub address: String,
    secret: String,
    pub started_at: u64,
}

impl BackendRecord {
    pub const PROTOCOL_VERSION: u16 = 1;
    const HIDDEN: &'static str = "<hidden>";

    #[must_use]
    pub fn new(product: &ProductIdentity, address: String, secret: &BackendSecret) -> Self {
        Self {
            protocol_version: Self::PROTOCOL_VERSION,
            product: product.name,
            version: product.version.clone(),
            commit: product.commit.clone(),
            pid: std::process::id(),
            address,
            secret: secret.text().to_owned(),
            started_at: Self::now_ms(),
        }
    }

    #[must_use]
    pub fn secret(&self) -> BackendSecret {
        BackendSecret::from_text(self.secret.clone())
    }

    pub fn write(&self, folder: &RendezvousFolder) -> io::Result<()> {
        folder.create()?;
        let text = serde_json::to_vec_pretty(self).map_err(io::Error::other)?;
        let temporary = folder.path().join(format!(
            "{}.{}.tmp",
            RendezvousFolder::RECORD_FILE,
            self.pid
        ));
        PrivateFile::write(&temporary, &text)?;
        std::fs::rename(&temporary, folder.record_path())
    }

    pub fn read(folder: &RendezvousFolder) -> io::Result<Option<Self>> {
        let path = folder.record_path();
        let text = Self::text_if_present(&path)?;
        text.map(|text| Self::checked_record(&path, &text))
            .transpose()
    }

    pub fn remove(folder: &RendezvousFolder) -> io::Result<()> {
        Self::ignore_missing(std::fs::remove_file(folder.record_path()))
    }

    fn checked_record(path: &std::path::Path, text: &str) -> io::Result<Self> {
        PrivateFile::require_private(path)?;
        serde_json::from_str(text).map_err(|error| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("{} is not a valid backend record: {error}", path.display()),
            )
        })
    }

    fn text_if_present(path: &std::path::Path) -> io::Result<Option<String>> {
        match std::fs::read_to_string(path) {
            Ok(text) => Ok(Some(text)),
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
            Err(error) => Err(error),
        }
    }

    fn ignore_missing(result: io::Result<()>) -> io::Result<()> {
        match result {
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(()),
            other => other,
        }
    }

    fn now_ms() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |elapsed| {
                u64::try_from(elapsed.as_millis()).unwrap_or(u64::MAX)
            })
    }
}

impl fmt::Debug for BackendRecord {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("BackendRecord")
            .field("protocol_version", &self.protocol_version)
            .field("product", &self.product)
            .field("version", &self.version)
            .field("commit", &self.commit)
            .field("pid", &self.pid)
            .field("address", &self.address)
            .field("secret", &Self::HIDDEN)
            .field("started_at", &self.started_at)
            .finish()
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::BackendRecord;
    use crate::backend_secret::BackendSecret;
    use crate::rendezvous_folder::RendezvousFolder;
    use crate::test_folder::TestFolder;
    use tachyon_contracts::{ProductIdentity, ProductName};

    fn kyckr() -> ProductIdentity {
        ProductIdentity {
            name: ProductName::Kyckr,
            version: String::from("26.48.1"),
            commit: Some(String::from("def5678")),
        }
    }

    fn folder(base: &TestFolder, project: &TestFolder) -> RendezvousFolder {
        RendezvousFolder::under(base.path(), project.path()).expect("folder")
    }

    #[test]
    fn a_written_record_reads_back_with_the_same_secret_and_no_temporary_file() {
        let base = TestFolder::new("base").expect("base");
        let project = TestFolder::new("project").expect("project");
        let folder = folder(&base, &project);
        let secret = BackendSecret::fresh().expect("secret");
        let record = BackendRecord::new(&kyckr(), String::from("127.0.0.1:53110"), &secret);
        record.write(&folder).expect("write");
        let read = BackendRecord::read(&folder)
            .expect("read")
            .expect("present");
        assert_eq!(read, record);
        assert_eq!(read.secret().text(), secret.text());
        assert_eq!(read.pid, std::process::id());
        let names: Vec<_> = std::fs::read_dir(folder.path())
            .expect("list")
            .map(|entry| entry.expect("entry").file_name())
            .collect();
        assert_eq!(names, vec![std::ffi::OsString::from("backend.json")]);
    }

    #[test]
    fn the_record_has_exactly_the_fields_of_the_rendezvous_format() {
        let secret = BackendSecret::from_text(String::from("s"));
        let record = BackendRecord::new(&kyckr(), String::from("127.0.0.1:1"), &secret);
        let value = serde_json::to_value(&record).expect("json");
        let mut names: Vec<_> = value.as_object().expect("object").keys().cloned().collect();
        names.sort();
        assert_eq!(
            names,
            [
                "address",
                "commit",
                "pid",
                "product",
                "protocol_version",
                "secret",
                "started_at",
                "version"
            ]
        );
        assert_eq!(value["product"], "kyckr");
    }

    #[test]
    fn a_missing_record_reads_as_none_and_removing_it_again_is_fine() {
        let base = TestFolder::new("base").expect("base");
        let project = TestFolder::new("project").expect("project");
        let folder = folder(&base, &project);
        assert!(BackendRecord::read(&folder).expect("read").is_none());
        BackendRecord::remove(&folder).expect("remove");
    }

    #[test]
    fn the_debug_text_never_shows_the_secret() {
        let secret = BackendSecret::from_text(String::from("very-secret-value"));
        let record = BackendRecord::new(&kyckr(), String::from("127.0.0.1:1"), &secret);
        let text = format!("{record:?}");
        assert!(!text.contains("very-secret-value"), "{text}");
        assert!(text.contains("<hidden>"), "{text}");
    }

    #[cfg(unix)]
    #[test]
    fn a_record_that_others_can_read_is_refused() {
        use std::os::unix::fs::PermissionsExt as _;
        let base = TestFolder::new("base").expect("base");
        let project = TestFolder::new("project").expect("project");
        let folder = folder(&base, &project);
        let secret = BackendSecret::fresh().expect("secret");
        BackendRecord::new(&kyckr(), String::from("127.0.0.1:1"), &secret)
            .write(&folder)
            .expect("write");
        std::fs::set_permissions(folder.record_path(), std::fs::Permissions::from_mode(0o644))
            .expect("mode");
        let error = BackendRecord::read(&folder).expect_err("refused");
        assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
        assert!(!error.to_string().contains(secret.text()), "{error}");
    }
}
