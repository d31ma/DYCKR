use std::fs::File;
use std::io;
use std::panic::{self, AssertUnwindSafe};
use std::path::Path;
use windows_permissions::constants::{AceFlags, AceType, SeObjectType, SecurityInformation};
use windows_permissions::{Ace, Acl, SecurityDescriptor, Sid, wrappers};

pub struct WindowsAccessList;

impl WindowsAccessList {
    const NO_ACCESS_LIST: &'static str = "NO_ACCESS_CONTROL";
    const TRUSTED: [&'static str; 3] = ["S-1-5-18", "S-1-5-32-544", "S-1-3-4"];
    const ALLOW_TYPES: [AceType; 4] = [
        AceType::ACCESS_ALLOWED_ACE_TYPE,
        AceType::ACCESS_ALLOWED_CALLBACK_ACE_TYPE,
        AceType::ACCESS_ALLOWED_OBJECT_ACE_TYPE,
        AceType::ACCESS_ALLOWED_CALLBACK_OBJECT_ACE_TYPE,
    ];

    pub fn require_owner_only(path: &Path, file: &File) -> io::Result<()> {
        let outcome = panic::catch_unwind(AssertUnwindSafe(|| Self::check(path, file)));
        outcome.unwrap_or_else(|_| Err(Self::unreadable(path)))
    }

    fn check(path: &Path, file: &File) -> io::Result<()> {
        let descriptor = wrappers::GetSecurityInfo(
            file,
            SeObjectType::SE_FILE_OBJECT,
            SecurityInformation::Owner | SecurityInformation::Dacl,
        )?;
        Self::check_descriptor(path, &descriptor)
    }

    fn check_descriptor(path: &Path, descriptor: &SecurityDescriptor) -> io::Result<()> {
        Self::refuse_missing_list(path, descriptor)?;
        let owner = Self::owner_text(path, descriptor)?;
        let list = Self::access_list(path, descriptor)?;
        let others = Self::other_users(path, list, &owner)?;
        Self::refuse_other_users(path, &others)
    }

    fn refuse_missing_list(path: &Path, descriptor: &SecurityDescriptor) -> io::Result<()> {
        let text = descriptor.as_sddl()?;
        if text.to_string_lossy().contains(Self::NO_ACCESS_LIST) {
            return Err(Self::open_to_everyone(path));
        }
        Ok(())
    }

    fn owner_text(path: &Path, descriptor: &SecurityDescriptor) -> io::Result<String> {
        let owner = descriptor
            .owner()
            .ok_or_else(|| Self::without_owner(path))?;
        Self::sid_text(owner)
    }

    fn access_list<'a>(path: &Path, descriptor: &'a SecurityDescriptor) -> io::Result<&'a Acl> {
        descriptor
            .dacl()
            .ok_or_else(|| Self::open_to_everyone(path))
    }

    fn other_users(path: &Path, list: &Acl, owner: &str) -> io::Result<Vec<String>> {
        let mut others = Vec::new();
        for index in 0..list.len() {
            let entry = list.get_ace(index).ok_or_else(|| Self::unreadable(path))?;
            others.extend(Self::other_user(path, entry, owner)?);
        }
        Ok(others)
    }

    fn other_user(path: &Path, entry: &Ace, owner: &str) -> io::Result<Option<String>> {
        if Self::grants_nothing_here(entry) {
            return Ok(None);
        }
        let sid = entry.sid().ok_or_else(|| Self::unreadable(path))?;
        let text = Self::sid_text(sid)?;
        Ok(Self::unless_trusted(text, owner))
    }

    fn grants_nothing_here(entry: &Ace) -> bool {
        !Self::ALLOW_TYPES.contains(&entry.ace_type())
            || entry.flags().contains(AceFlags::InheritOnly)
            || entry.mask().is_empty()
    }

    fn unless_trusted(text: String, owner: &str) -> Option<String> {
        let trusted = text == owner || Self::TRUSTED.contains(&text.as_str());
        (!trusted).then_some(text)
    }

    fn sid_text(sid: &Sid) -> io::Result<String> {
        let text = wrappers::ConvertSidToStringSid(sid)?;
        Ok(text.to_string_lossy().into_owned())
    }

    fn refuse_other_users(path: &Path, others: &[String]) -> io::Result<()> {
        if others.is_empty() {
            return Ok(());
        }
        Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!(
                "{} can be used by other users ({}); only its owner may read it: {}",
                path.display(),
                others.join(", "),
                Self::fix(path)
            ),
        ))
    }

    fn open_to_everyone(path: &Path) -> io::Error {
        io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!(
                "{} has no access list, so every user can use it; only its owner may read it: {}",
                path.display(),
                Self::fix(path)
            ),
        )
    }

    fn without_owner(path: &Path) -> io::Error {
        io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!(
                "{} has no owner, so the file is refused; {}",
                path.display(),
                Self::fix(path)
            ),
        )
    }

    fn unreadable(path: &Path) -> io::Error {
        io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!(
                "the access list of {} could not be read, so the file is refused; {}",
                path.display(),
                Self::fix(path)
            ),
        )
    }

    fn fix(path: &Path) -> String {
        format!(
            "run `icacls \"{0}\" /setowner \"%USERNAME%\"` and then `icacls \"{0}\" /inheritance:r /grant:r \"%USERNAME%:R\"`",
            path.display()
        )
    }
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::WindowsAccessList;
    use std::path::Path;
    use windows_permissions::{LocalBox, SecurityDescriptor};

    const USERS: &str = "S-1-5-32-545";

    fn result(text: &str) -> std::io::Result<()> {
        let descriptor: LocalBox<SecurityDescriptor> = text.parse().expect("descriptor");
        WindowsAccessList::check_descriptor(Path::new("backend.key"), &descriptor)
    }

    fn refusal(text: &str) -> String {
        let error = result(text).expect_err("refused");
        assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
        error.to_string()
    }

    #[test]
    fn the_owner_system_and_administrators_may_have_access() {
        result("O:BUD:(A;;FA;;;BU)(A;;FA;;;SY)(A;;FA;;;BA)").expect("passes");
    }

    #[test]
    fn the_owner_rights_entry_counts_as_the_owner() {
        result("O:SYD:(A;;FR;;;OW)").expect("passes");
    }

    #[test]
    fn another_user_with_access_is_refused_by_name() {
        let message = refusal("O:SYD:(A;;FR;;;SY)(A;;FR;;;BU)");
        assert!(message.contains(USERS), "{message}");
        assert!(message.contains("icacls"), "{message}");
    }

    #[test]
    fn deny_and_inherit_only_entries_give_no_access() {
        result("O:SYD:(D;;FR;;;BU)(A;IO;FR;;;BU)").expect("passes");
    }

    #[test]
    fn a_missing_owner_is_refused() {
        let message = refusal("D:(A;;FR;;;SY)");
        assert!(message.contains("has no owner"), "{message}");
    }

    #[test]
    fn a_null_access_list_is_refused_not_crashed() {
        let message = refusal("O:SYD:NO_ACCESS_CONTROL");
        assert!(message.contains("has no access list"), "{message}");
    }

    #[test]
    fn a_missing_access_list_is_refused() {
        let message = refusal("O:SY");
        assert!(message.contains("has no access list"), "{message}");
    }
}
