pub struct LauncherCommands;

impl LauncherCommands {
    pub const PAIRED_COMMANDS: [&'static str; 4] = ["start", "serve", "dev", "preview"];
    pub const SEQUENTIAL_COMMANDS: [&'static str; 2] = ["test", "doctor"];
    pub const COMBINED_COMMANDS: [&'static str; 6] =
        ["start", "serve", "dev", "preview", "test", "doctor"];
    pub const FRONTEND_LONG_RUNNING_COMMANDS: [&'static str; 4] =
        ["start", "serve", "dev", "preview"];
    pub const BACKEND_LONG_RUNNING_COMMANDS: [&'static str; 1] = ["serve"];

    #[must_use]
    pub fn is_combined(command: &str) -> bool {
        Self::COMBINED_COMMANDS.contains(&command)
    }

    #[must_use]
    pub fn runs_as_pair(command: &str) -> bool {
        Self::PAIRED_COMMANDS.contains(&command)
    }

    #[must_use]
    pub fn runs_in_sequence(command: &str) -> bool {
        Self::SEQUENTIAL_COMMANDS.contains(&command)
    }
}
