use crate::backend_secret::BackendSecret;
use crate::private_file::PrivateFile;
use crate::private_folder::PrivateFolder;
use crate::rendezvous_folder::RendezvousFolder;
use serde::{Deserialize, Serialize};
use std::fmt;
use std::fs::File;
use std::io::{self, Read as _};
use std::path::Path;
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
    const RANDOM_BYTES: usize = 16;
    const RANDOM_HEX_DIGITS: usize = 32;
    const NAME_SEPARATOR: char = '.';
    const TEMPORARY_END: &'static str = ".tmp";
    const BOTH: [bool; 2] = [true, true];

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
        let private = PrivateFolder::make(folder.path())?;
        Self::remove_stale_temporaries(&private)?;
        let text = serde_json::to_vec_pretty(self).map_err(io::Error::other)?;
        let temporary = Self::temporary_name()?;
        private.write_new(&temporary, &text)?;
        private.rename_or_remove(&temporary, RendezvousFolder::RECORD_FILE)
    }

    pub fn read(folder: &RendezvousFolder) -> io::Result<Option<Self>> {
        let path = folder.record_path();
        let file = Self::open_checked_if_present(folder)?;
        file.map(|file| Self::checked_record(&path, file))
            .transpose()
    }

    pub fn remove(folder: &RendezvousFolder) -> io::Result<()> {
        Self::remove_checked(folder).or_else(Self::missing_is_fine)
    }

    fn remove_checked(folder: &RendezvousFolder) -> io::Result<()> {
        PrivateFolder::open(folder.path())?.remove(RendezvousFolder::RECORD_FILE)
    }

    fn temporary_name() -> io::Result<String> {
        let mut bytes = [0_u8; Self::RANDOM_BYTES];
        getrandom::fill(&mut bytes).map_err(|error| io::Error::other(error.to_string()))?;
        Ok(format!(
            "{}.{:032x}{}",
            RendezvousFolder::RECORD_FILE,
            u128::from_be_bytes(bytes),
            Self::TEMPORARY_END
        ))
    }

    fn remove_stale_temporaries(private: &PrivateFolder) -> io::Result<()> {
        for name in Self::temporary_names(private)? {
            Self::remove_if_own(private, &name)?;
        }
        Ok(())
    }

    fn temporary_names(private: &PrivateFolder) -> io::Result<Vec<String>> {
        let mut names = private.names()?;
        names.retain(|name| Self::has_temporary_name(name));
        Ok(names)
    }

    fn has_temporary_name(name: &str) -> bool {
        let middle = name
            .strip_prefix(RendezvousFolder::RECORD_FILE)
            .and_then(|rest| rest.strip_prefix(Self::NAME_SEPARATOR))
            .and_then(|rest| rest.strip_suffix(Self::TEMPORARY_END))
            .unwrap_or_default();
        Self::is_random_hex(middle)
    }

    fn is_random_hex(text: &str) -> bool {
        let checks = [
            text.len() == Self::RANDOM_HEX_DIGITS,
            text.bytes().all(|byte| byte.is_ascii_hexdigit()),
        ];
        checks == Self::BOTH
    }

    fn remove_if_own(private: &PrivateFolder, name: &str) -> io::Result<()> {
        if !private.is_own_regular_file(name)? {
            return Ok(());
        }
        private.remove(name)
    }

    fn checked_record(path: &Path, mut file: File) -> io::Result<Self> {
        PrivateFile::require_private_open(path, &file)?;
        let mut text = String::new();
        file.read_to_string(&mut text)?;
        serde_json::from_str(&text).map_err(|error| {
            io::Error::new(
                io::ErrorKind::InvalidData,
                format!("{} is not a valid backend record: {error}", path.display()),
            )
        })
    }

    fn open_checked_if_present(folder: &RendezvousFolder) -> io::Result<Option<File>> {
        Self::open_checked(folder)
            .map(Some)
            .or_else(Self::missing_is_none)
    }

    fn open_checked(folder: &RendezvousFolder) -> io::Result<File> {
        PrivateFolder::open(folder.path())?.open_for_reading(RendezvousFolder::RECORD_FILE)
    }

    fn missing_is_none(error: io::Error) -> io::Result<Option<File>> {
        if error.kind() == io::ErrorKind::NotFound {
            return Ok(None);
        }
        Err(error)
    }

    fn missing_is_fine(error: io::Error) -> io::Result<()> {
        if error.kind() == io::ErrorKind::NotFound {
            return Ok(());
        }
        Err(error)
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
    use crate::private_folder::PrivateFolder;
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
        let run = base.path().join("yckr").join("run");
        RendezvousFolder::under(&run, project.path()).expect("folder")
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

    #[cfg(windows)]
    #[test]
    fn a_record_in_a_new_folder_can_be_read_back_on_windows() {
        let base = TestFolder::new("base").expect("base");
        let project = TestFolder::new("project").expect("project");
        let folder = folder(&base, &project);
        let secret = BackendSecret::fresh().expect("secret");
        BackendRecord::new(&kyckr(), String::from("127.0.0.1:1"), &secret)
            .write(&folder)
            .expect("write");
        let read = BackendRecord::read(&folder).expect("read").expect("record");
        assert_eq!(read.secret().text(), secret.text());
    }

    #[cfg(windows)]
    #[test]
    fn a_record_whose_access_list_was_widened_later_is_refused() {
        let base = TestFolder::new("base").expect("base");
        let project = TestFolder::new("project").expect("project");
        let folder = folder(&base, &project);
        let secret = BackendSecret::fresh().expect("secret");
        BackendRecord::new(&kyckr(), String::from("127.0.0.1:1"), &secret)
            .write(&folder)
            .expect("write");
        let output = std::process::Command::new("icacls")
            .arg(folder.record_path())
            .args(["/grant", "*S-1-5-32-545:R"])
            .output()
            .expect("icacls");
        assert!(output.status.success(), "icacls: {output:?}");
        let error = BackendRecord::read(&folder).expect_err("refused");
        assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
        assert!(error.to_string().contains("S-1-5-32-545"), "{error}");
        assert!(error.to_string().contains("icacls"), "{error}");
        assert!(!error.to_string().contains(secret.text()), "{error}");
    }

    #[test]
    fn stale_temporary_records_of_this_user_are_removed_and_other_files_are_kept() {
        let base = TestFolder::new("base").expect("base");
        let project = TestFolder::new("project").expect("project");
        let folder = folder(&base, &project);
        let private = PrivateFolder::make(folder.path()).expect("folder");
        let stale = "backend.json.0123456789abcdef0123456789abcdef.tmp";
        private.write_new(stale, b"old").expect("stale");
        let notes = folder.path().join("backend.json.notes.tmp");
        std::fs::write(&notes, b"keep").expect("notes");
        let named_folder = folder
            .path()
            .join("backend.json.fedcba9876543210fedcba9876543210.tmp");
        std::fs::create_dir(&named_folder).expect("folder with the name");
        let secret = BackendSecret::fresh().expect("secret");
        BackendRecord::new(&kyckr(), String::from("127.0.0.1:1"), &secret)
            .write(&folder)
            .expect("write");
        assert!(!folder.path().join(stale).exists());
        assert!(notes.exists());
        assert!(named_folder.is_dir());
        assert!(folder.record_path().exists());
    }

    #[cfg(windows)]
    #[test]
    fn a_record_is_not_removed_from_a_folder_that_other_users_can_read() {
        let base = TestFolder::new("base").expect("base");
        let project = TestFolder::new("project").expect("project");
        let folder = folder(&base, &project);
        let secret = BackendSecret::fresh().expect("secret");
        BackendRecord::new(&kyckr(), String::from("127.0.0.1:1"), &secret)
            .write(&folder)
            .expect("write");
        let output = std::process::Command::new("icacls")
            .arg(folder.path())
            .args(["/grant", "*S-1-5-32-545:(R)"])
            .output()
            .expect("icacls");
        assert!(output.status.success(), "icacls: {output:?}");
        let error = BackendRecord::remove(&folder).expect_err("refused");
        assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
        assert!(folder.record_path().exists());
    }

    #[cfg(unix)]
    #[test]
    fn a_record_is_not_removed_from_a_folder_that_other_users_can_read() {
        use std::os::unix::fs::PermissionsExt as _;
        let base = TestFolder::new("base").expect("base");
        let project = TestFolder::new("project").expect("project");
        let folder = folder(&base, &project);
        let secret = BackendSecret::fresh().expect("secret");
        BackendRecord::new(&kyckr(), String::from("127.0.0.1:1"), &secret)
            .write(&folder)
            .expect("write");
        std::fs::set_permissions(folder.path(), std::fs::Permissions::from_mode(0o755))
            .expect("mode");
        let error = BackendRecord::remove(&folder).expect_err("refused");
        assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
        assert!(folder.record_path().exists());
    }

    #[cfg(windows)]
    #[test]
    fn a_new_record_replaces_the_old_one_and_keeps_its_own_owner_only_list() {
        use crate::windows_account_id::WindowsAccountId;
        use crate::windows_owner_only::WindowsOwnerOnly;
        use windows_permissions::constants::{SeObjectType, SecurityInformation};
        use windows_permissions::wrappers;
        let base = TestFolder::new("base").expect("base");
        let project = TestFolder::new("project").expect("project");
        let folder = folder(&base, &project);
        let first = BackendSecret::fresh().expect("secret");
        BackendRecord::new(&kyckr(), String::from("127.0.0.1:1"), &first)
            .write(&folder)
            .expect("first write");
        let second = BackendSecret::fresh().expect("secret");
        BackendRecord::new(&kyckr(), String::from("127.0.0.1:2"), &second)
            .write(&folder)
            .expect("second write");
        let read = BackendRecord::read(&folder).expect("read").expect("record");
        assert_eq!(read.secret().text(), second.text());
        let handle = WindowsOwnerOnly::open_for_security(&folder.record_path()).expect("open");
        let descriptor = wrappers::GetSecurityInfo(
            &handle,
            SeObjectType::SE_FILE_OBJECT,
            SecurityInformation::Owner | SecurityInformation::Dacl,
        )
        .expect("descriptor");
        let text = descriptor
            .as_sddl()
            .expect("text")
            .to_string_lossy()
            .into_owned();
        let me = WindowsAccountId::current().expect("account id");
        assert!(text.starts_with(&format!("O:{me}D:P")), "{text}");
        assert_eq!(text.matches('(').count(), 1, "{text}");
        assert!(text.ends_with(&format!("(A;;FA;;;{me})")), "{text}");
    }

    #[cfg(windows)]
    #[test]
    fn a_record_in_a_folder_that_other_users_can_read_is_refused_on_read() {
        let base = TestFolder::new("base").expect("base");
        let project = TestFolder::new("project").expect("project");
        let folder = folder(&base, &project);
        let secret = BackendSecret::fresh().expect("secret");
        BackendRecord::new(&kyckr(), String::from("127.0.0.1:1"), &secret)
            .write(&folder)
            .expect("write");
        let output = std::process::Command::new("icacls")
            .arg(folder.path())
            .args(["/grant", "*S-1-5-32-545:(R)"])
            .output()
            .expect("icacls");
        assert!(output.status.success(), "icacls: {output:?}");
        let error = BackendRecord::read(&folder).expect_err("refused");
        assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
        assert!(error.to_string().contains("S-1-5-32-545"), "{error}");
        assert!(!error.to_string().contains(secret.text()), "{error}");
    }

    #[cfg(unix)]
    #[test]
    fn a_record_in_a_folder_that_other_users_can_read_is_refused_on_read() {
        use std::os::unix::fs::PermissionsExt as _;
        let base = TestFolder::new("base").expect("base");
        let project = TestFolder::new("project").expect("project");
        let folder = folder(&base, &project);
        let secret = BackendSecret::fresh().expect("secret");
        BackendRecord::new(&kyckr(), String::from("127.0.0.1:1"), &secret)
            .write(&folder)
            .expect("write");
        std::fs::set_permissions(folder.path(), std::fs::Permissions::from_mode(0o750))
            .expect("mode");
        let error = BackendRecord::read(&folder).expect_err("refused");
        assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
        assert!(!error.to_string().contains(secret.text()), "{error}");
    }

    #[test]
    fn a_present_folder_without_a_record_reads_as_none() {
        let base = TestFolder::new("base").expect("base");
        let project = TestFolder::new("project").expect("project");
        let folder = folder(&base, &project);
        folder.create().expect("folder");
        assert!(BackendRecord::read(&folder).expect("read").is_none());
    }

    #[cfg(unix)]
    #[test]
    fn a_record_that_is_a_symbolic_link_is_refused_on_read() {
        let base = TestFolder::new("base").expect("base");
        let project = TestFolder::new("project").expect("project");
        let folder = folder(&base, &project);
        let secret = BackendSecret::fresh().expect("secret");
        BackendRecord::new(&kyckr(), String::from("127.0.0.1:1"), &secret)
            .write(&folder)
            .expect("write");
        let moved = folder.path().join("elsewhere.json");
        std::fs::rename(folder.record_path(), &moved).expect("move");
        std::os::unix::fs::symlink(&moved, folder.record_path()).expect("link");
        let error = BackendRecord::read(&folder).expect_err("refused");
        assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
        assert!(error.to_string().contains("symbolic link"), "{error}");
        assert!(!error.to_string().contains(secret.text()), "{error}");
    }
}
