pub struct ControlTokenForm;

impl ControlTokenForm {
    pub const LENGTH: usize = 43;
    pub const RANDOM_BYTES: usize = 32;

    #[must_use]
    pub fn matches(text: &str) -> bool {
        Self::length_fits(text) && Self::characters_fit(text)
    }

    fn length_fits(text: &str) -> bool {
        text.len() == Self::LENGTH
    }

    fn characters_fit(text: &str) -> bool {
        text.bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-'))
    }
}
