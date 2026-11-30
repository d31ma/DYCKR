use std::fmt;

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use tachyon_contracts::ControlTokenForm;

pub struct ControlToken {
    value: String,
}

impl ControlToken {
    const HIDDEN: &'static str = "ControlToken(<hidden>)";

    pub fn fresh() -> Result<Self, String> {
        let mut entropy = [0_u8; ControlTokenForm::RANDOM_BYTES];
        getrandom::fill(&mut entropy)
            .map_err(|error| format!("cannot make the control token: {error}"))?;
        Ok(Self {
            value: URL_SAFE_NO_PAD.encode(entropy),
        })
    }

    pub fn stdin_line(&self) -> String {
        format!("{}\n", self.value)
    }

    pub fn matches(&self, supplied: &str) -> bool {
        Self::constant_time_equal(supplied.as_bytes(), self.value.as_bytes())
    }

    fn constant_time_equal(supplied: &[u8], expected: &[u8]) -> bool {
        let difference = supplied
            .iter()
            .zip(expected)
            .fold(0_u8, |difference, (left, right)| {
                difference | (left ^ right)
            });
        [supplied.len() == expected.len(), difference == 0] == [true, true]
    }
}

impl fmt::Debug for ControlToken {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(Self::HIDDEN)
    }
}

#[cfg(test)]
mod tests {
    use super::ControlToken;
    use tachyon_contracts::ControlTokenForm;

    #[test]
    fn a_fresh_token_has_the_token_form_and_is_new_each_time() -> Result<(), String> {
        let first = ControlToken::fresh()?;
        let second = ControlToken::fresh()?;
        let line = first.stdin_line();
        assert!(ControlTokenForm::matches(line.trim_end()));
        assert!(line.ends_with('\n'));
        assert!(!second.matches(line.trim_end()));
        Ok(())
    }

    #[test]
    fn a_token_matches_only_itself() -> Result<(), String> {
        let token = ControlToken::fresh()?;
        let line = token.stdin_line();
        assert!(token.matches(line.trim_end()));
        assert!(!token.matches(""));
        assert!(!token.matches(&line));
        Ok(())
    }

    #[test]
    fn the_debug_text_hides_the_token() -> Result<(), String> {
        let token = ControlToken::fresh()?;
        let text = format!("{token:?}");
        assert!(!text.contains(token.stdin_line().trim_end()));
        Ok(())
    }
}
