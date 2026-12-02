use std::fs::File;
use std::io;
use std::panic::{self, AssertUnwindSafe};
use std::path::Path;

use crate::windows_account_id::WindowsAccountId;
use windows_permissions::constants::{AceFlags, AceType, SeObjectType, SecurityInformation};
use windows_permissions::{
    Ace as AccessEntry, Acl as EntryList, LocalBox, SecurityDescriptor, Sid as AccountId, wrappers,
};

pub struct WindowsAccessList;

impl WindowsAccessList {
    const NO_ACCESS_LIST: &'static str = "NO_ACCESS_CONTROL";
    const OWNER_ONLY: &'static str = "only its owner may read it";
    const SYSTEM: &'static str = "S-1-5-18";
    const ADMINISTRATORS: &'static str = "S-1-5-32-544";
    const OWNER_RIGHTS: &'static str = "S-1-3-4";
    const CREATOR_OWNER: &'static str = "S-1-3-0";
    const ALLOW_KINDS: [AceType; 4] = [
        AceType::ACCESS_ALLOWED_ACE_TYPE,
        AceType::ACCESS_ALLOWED_CALLBACK_ACE_TYPE,
        AceType::ACCESS_ALLOWED_OBJECT_ACE_TYPE,
        AceType::ACCESS_ALLOWED_CALLBACK_OBJECT_ACE_TYPE,
    ];
    const ALL_THREE: [bool; 3] = [true, true, true];

    pub fn require_owner_only(path: &Path, file: &File) -> io::Result<()> {
        Self::guarded(path, || Self::check(path, file, false))
    }

    pub fn require_private_parent(path: &Path, folder: &File) -> io::Result<()> {
        Self::guarded(path, || Self::check(path, folder, true))
    }

    pub fn is_owned_by_this_user(path: &Path, file: &File) -> io::Result<bool> {
        Self::guarded(path, || Self::owned_by_this_user(path, file))
    }

    fn guarded<T>(path: &Path, work: impl FnOnce() -> io::Result<T>) -> io::Result<T> {
        let outcome = panic::catch_unwind(AssertUnwindSafe(work));
        outcome.unwrap_or_else(|_| Err(Self::unreadable(path)))
    }

    fn descriptor_of(file: &File) -> io::Result<LocalBox<SecurityDescriptor>> {
        wrappers::GetSecurityInfo(
            file,
            SeObjectType::SE_FILE_OBJECT,
            SecurityInformation::Owner | SecurityInformation::Dacl,
        )
    }

    fn check(path: &Path, file: &File, parent: bool) -> io::Result<()> {
        let descriptor = Self::descriptor_of(file)?;
        let me = WindowsAccountId::current()?;
        Self::check_descriptor(path, &descriptor, &me, parent)
    }

    fn owned_by_this_user(path: &Path, file: &File) -> io::Result<bool> {
        let descriptor = Self::descriptor_of(file)?;
        let owner = Self::owner_text(path, &descriptor)?;
        Ok(owner == WindowsAccountId::current()?)
    }

    fn check_descriptor(
        path: &Path,
        descriptor: &SecurityDescriptor,
        me: &str,
        parent: bool,
    ) -> io::Result<()> {
        Self::refuse_missing_list(path, descriptor)?;
        let owner = Self::owner_text(path, descriptor)?;
        Self::require_trusted_owner(path, &owner, me)?;
        let list = Self::entry_list(path, descriptor)?;
        let trusted = Self::trusted_accounts(owner, me, parent);
        let others = Self::other_accounts(path, list, &trusted, parent)?;
        Self::refuse_other_accounts(path, &others)
    }

    fn trusted_accounts(owner: String, me: &str, parent: bool) -> Vec<String> {
        let mut trusted = vec![
            owner,
            Self::SYSTEM.to_owned(),
            Self::ADMINISTRATORS.to_owned(),
            Self::OWNER_RIGHTS.to_owned(),
        ];
        if parent {
            trusted.extend([me.to_owned(), Self::CREATOR_OWNER.to_owned()]);
        }
        trusted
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
        Self::account_text(owner)
    }

    fn require_trusted_owner(path: &Path, owner: &str, me: &str) -> io::Result<()> {
        if Self::is_trusted_owner(owner, me) {
            return Ok(());
        }
        Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!(
                "{} is owned by {owner}, not by this user ({me}), SYSTEM or Administrators; {}",
                path.display(),
                Self::fix(path)
            ),
        ))
    }

    fn is_trusted_owner(owner: &str, me: &str) -> bool {
        [me, Self::SYSTEM, Self::ADMINISTRATORS].contains(&owner)
    }

    fn entry_list<'a>(
        path: &Path,
        descriptor: &'a SecurityDescriptor,
    ) -> io::Result<&'a EntryList> {
        descriptor
            .dacl()
            .ok_or_else(|| Self::open_to_everyone(path))
    }

    fn other_accounts(
        path: &Path,
        list: &EntryList,
        trusted: &[String],
        parent: bool,
    ) -> io::Result<Vec<String>> {
        let mut others = Vec::new();
        for index in 0..list.len() {
            let entry = list.get_ace(index).ok_or_else(|| Self::unreadable(path))?;
            others.extend(Self::other_account(path, entry, trusted, parent)?);
        }
        Ok(others)
    }

    fn other_account(
        path: &Path,
        entry: &AccessEntry,
        trusted: &[String],
        parent: bool,
    ) -> io::Result<Option<String>> {
        if !Self::gives_access(entry, parent) {
            return Ok(None);
        }
        let account = entry.sid().ok_or_else(|| Self::unreadable(path))?;
        let text = Self::account_text(account)?;
        Ok(Self::unless_trusted(text, trusted))
    }

    fn gives_access(entry: &AccessEntry, parent: bool) -> bool {
        let checks = [
            Self::allows(entry),
            Self::reaches_this_object(entry, parent),
            Self::grants_rights(entry),
        ];
        checks == Self::ALL_THREE
    }

    fn allows(entry: &AccessEntry) -> bool {
        Self::ALLOW_KINDS.contains(&entry.ace_type())
    }

    fn reaches_this_object(entry: &AccessEntry, parent: bool) -> bool {
        let inherit_only = entry.flags().contains(AceFlags::InheritOnly);
        [parent, !inherit_only].contains(&true)
    }

    fn grants_rights(entry: &AccessEntry) -> bool {
        !entry.mask().is_empty()
    }

    fn unless_trusted(text: String, trusted: &[String]) -> Option<String> {
        (!trusted.contains(&text)).then_some(text)
    }

    fn account_text(account: &AccountId) -> io::Result<String> {
        let text = wrappers::ConvertSidToStringSid(account)?;
        Ok(text.to_string_lossy().into_owned())
    }

    fn refuse_other_accounts(path: &Path, others: &[String]) -> io::Result<()> {
        if others.is_empty() {
            return Ok(());
        }
        Err(io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!(
                "{} can be used by other users ({}); {}: {}",
                path.display(),
                others.join(", "),
                Self::OWNER_ONLY,
                Self::fix(path)
            ),
        ))
    }

    fn open_to_everyone(path: &Path) -> io::Error {
        io::Error::new(
            io::ErrorKind::PermissionDenied,
            format!(
                "{} has no access list, so every user can use it; {}: {}",
                path.display(),
                Self::OWNER_ONLY,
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
    const ME: &str = "S-1-5-21-111-222-333-1000";
    const OTHER: &str = "S-1-5-21-111-222-333-1001";

    fn result(text: &str) -> std::io::Result<()> {
        let descriptor: LocalBox<SecurityDescriptor> = text.parse().expect("descriptor");
        WindowsAccessList::check_descriptor(Path::new("backend.key"), &descriptor, ME, false)
    }

    fn parent_result(text: &str) -> std::io::Result<()> {
        let descriptor: LocalBox<SecurityDescriptor> = text.parse().expect("descriptor");
        WindowsAccessList::check_descriptor(Path::new("run"), &descriptor, ME, true)
    }

    fn refusal(text: &str) -> String {
        let error = result(text).expect_err("refused");
        assert_eq!(error.kind(), std::io::ErrorKind::PermissionDenied);
        error.to_string()
    }

    #[test]
    fn the_owner_system_and_administrators_may_have_access() {
        result(&format!("O:{ME}D:(A;;FA;;;{ME})(A;;FA;;;SY)(A;;FA;;;BA)")).expect("passes");
    }

    #[test]
    fn the_owner_rights_entry_counts_as_the_owner() {
        result("O:SYD:(A;;FR;;;OW)").expect("passes");
    }

    #[test]
    fn another_user_with_access_is_refused_by_name() {
        let message = refusal("O:SYD:(A;;FR;;;SY)(A;;FR;;;BU)");
        assert!(message.contains(USERS), "{message}");
        assert!(message.contains("only its owner may read it"), "{message}");
        assert!(message.contains("icacls"), "{message}");
    }

    #[test]
    fn deny_and_inherit_only_entries_give_no_access_to_a_file() {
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

    #[test]
    fn a_file_owned_by_another_account_with_its_own_entry_is_refused() {
        let message = refusal(&format!("O:{OTHER}D:(A;;FA;;;{OTHER})"));
        assert!(
            message.contains(&format!("is owned by {OTHER}")),
            "{message}"
        );
        assert!(message.contains("setowner"), "{message}");
    }

    #[test]
    fn a_file_owned_by_this_user_passes() {
        result(&format!("O:{ME}D:P(A;;FA;;;{ME})")).expect("passes");
    }

    #[test]
    fn a_file_owned_by_administrators_passes() {
        result("O:BAD:P(A;;FA;;;BA)").expect("passes");
    }

    #[test]
    fn a_file_owned_by_administrators_with_an_entry_for_this_user_is_refused() {
        let message = refusal(&format!("O:BAD:(A;;FA;;;BA)(A;;FA;;;{ME})"));
        assert!(message.contains(ME), "{message}");
    }

    #[test]
    fn a_parent_owned_by_administrators_may_give_this_user_access() {
        parent_result(&format!(
            "O:BAD:(A;OICI;FA;;;BA)(A;OICI;FA;;;SY)(A;OICI;FA;;;{ME})"
        ))
        .expect("passes");
    }

    #[test]
    fn a_parent_that_gives_the_users_group_access_is_refused() {
        let error = parent_result(&format!("O:{ME}D:(A;OICI;FA;;;{ME})(A;OICI;0x1301bf;;;BU)"))
            .expect_err("refused");
        assert!(error.to_string().contains(USERS), "{error}");
    }

    #[test]
    fn a_parent_with_an_inherit_only_grant_to_another_account_is_refused() {
        let error = parent_result(&format!("O:{ME}D:(A;OICI;FA;;;{ME})(A;OICIIO;FR;;;BU)"))
            .expect_err("refused");
        assert!(error.to_string().contains(USERS), "{error}");
    }

    #[test]
    fn a_parent_may_give_new_files_to_their_creator() {
        parent_result(&format!("O:{ME}D:(A;OICI;FA;;;{ME})(A;OICIIO;FA;;;CO)")).expect("passes");
    }

    #[test]
    fn a_parent_owned_by_another_account_is_refused() {
        let error = parent_result(&format!("O:{OTHER}D:(A;OICI;FA;;;{ME})")).expect_err("refused");
        assert!(
            error.to_string().contains(&format!("is owned by {OTHER}")),
            "{error}"
        );
    }
}
