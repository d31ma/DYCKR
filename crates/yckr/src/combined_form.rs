use tachyon_contracts::{LauncherCommands, LauncherFlags, LauncherRefusals};

pub struct CombinedForm;

impl CombinedForm {
    const BACKEND_COMMAND: &'static str = "serve";
    const PREVIEW: &'static str = "preview";
    const OPTION_MARK: char = '-';

    pub fn requested(args: &[String]) -> bool {
        Self::has(args, LauncherFlags::FRONTEND) && Self::has(args, LauncherFlags::BACKEND)
    }

    pub fn refusal(rest: &[String]) -> Option<&'static str> {
        let command = rest.first().map_or("", String::as_str);
        Self::command_refusal(command).or_else(|| Self::flag_refusal(command, rest))
    }

    pub fn runs_in_sequence(rest: &[String]) -> bool {
        rest.first()
            .is_some_and(|command| LauncherCommands::runs_in_sequence(command))
    }

    pub fn backend_arguments(rest: &[String]) -> Vec<String> {
        let root = rest
            .get(1)
            .filter(|argument| !argument.starts_with(Self::OPTION_MARK));
        std::iter::once(String::from(Self::BACKEND_COMMAND))
            .chain(root.cloned())
            .collect()
    }

    fn command_refusal(command: &str) -> Option<&'static str> {
        if LauncherCommands::is_combined(command) {
            return None;
        }
        Some(LauncherRefusals::COMBINED_COMMAND)
    }

    fn flag_refusal(command: &str, rest: &[String]) -> Option<&'static str> {
        if Self::has(rest, LauncherFlags::PRODUCTION) {
            return Some(LauncherRefusals::COMBINED_PRODUCTION);
        }
        Self::static_preview_refusal(command, rest)
    }

    fn static_preview_refusal(command: &str, rest: &[String]) -> Option<&'static str> {
        let static_preview = command == Self::PREVIEW && Self::has(rest, LauncherFlags::STATIC);
        static_preview.then_some(LauncherRefusals::COMBINED_STATIC)
    }

    fn has(args: &[String], flag: &str) -> bool {
        args.iter().any(|argument| argument == flag)
    }
}

#[cfg(test)]
mod tests {
    use super::CombinedForm;

    fn words(text: &str) -> Vec<String> {
        text.split_whitespace().map(String::from).collect()
    }

    #[test]
    fn both_product_flags_ask_for_the_combined_form() {
        assert!(CombinedForm::requested(&words("--kw --k serve .")));
        assert!(!CombinedForm::requested(&words("--kw serve .")));
        assert!(!CombinedForm::requested(&words("--k serve .")));
    }

    #[test]
    fn a_command_outside_the_list_is_refused() {
        assert!(CombinedForm::refusal(&words("build .")).is_some());
        assert!(CombinedForm::refusal(&words("serve .")).is_none());
        assert!(CombinedForm::refusal(&words("doctor .")).is_none());
    }

    #[test]
    fn production_and_static_preview_are_refused() {
        assert!(CombinedForm::refusal(&words("start . --production")).is_some());
        assert!(CombinedForm::refusal(&words("preview . --static")).is_some());
        assert!(CombinedForm::refusal(&words("serve . --static")).is_none());
    }

    #[test]
    fn the_backend_serves_the_same_root() {
        assert_eq!(
            CombinedForm::backend_arguments(&words("dev ./shop --open")),
            words("serve ./shop")
        );
        assert_eq!(
            CombinedForm::backend_arguments(&words("dev --open")),
            words("serve")
        );
    }

    #[test]
    fn test_and_doctor_run_in_sequence() {
        assert!(CombinedForm::runs_in_sequence(&words("test .")));
        assert!(!CombinedForm::runs_in_sequence(&words("serve .")));
    }
}
