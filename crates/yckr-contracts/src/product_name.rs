use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProductName {
    Kwyckr,
    Kyckr,
    Byckr,
}

impl ProductName {
    pub const KWYCKR: &'static str = "kwyckr";
    pub const KYCKR: &'static str = "kyckr";
    pub const BYCKR: &'static str = "byckr";

    #[must_use]
    pub fn text(self) -> &'static str {
        match self {
            Self::Kwyckr => Self::KWYCKR,
            Self::Kyckr => Self::KYCKR,
            Self::Byckr => Self::BYCKR,
        }
    }
}
