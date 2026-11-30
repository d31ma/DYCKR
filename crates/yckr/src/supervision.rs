use tachyon_contracts::LauncherCommands;

pub struct Supervision;

impl Supervision {
    const FRONTEND_FLAG: &'static str = "kw";
    const BACKEND_FLAG: &'static str = "k";

    pub fn applies(flag: &str, command: Option<&str>) -> bool {
        command.is_some_and(|command| Self::long_running(flag, command))
    }

    fn long_running(flag: &str, command: &str) -> bool {
        match flag {
            Self::FRONTEND_FLAG => {
                LauncherCommands::FRONTEND_LONG_RUNNING_COMMANDS.contains(&command)
            }
            Self::BACKEND_FLAG => {
                LauncherCommands::BACKEND_LONG_RUNNING_COMMANDS.contains(&command)
            }
            _ => false,
        }
    }
}
