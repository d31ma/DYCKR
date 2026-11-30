pub struct BackendCommands;

impl BackendCommands {
    pub const BACKEND_COMMANDS: [&'static str; 2] = ["serve", "--backend"];
}

#[cfg(test)]
mod tests {
    use super::BackendCommands;

    #[test]
    fn the_backend_child_is_started_with_serve_backend() {
        assert_eq!(BackendCommands::BACKEND_COMMANDS, ["serve", "--backend"]);
    }
}
