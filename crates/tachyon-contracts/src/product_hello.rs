use std::fmt;

use crate::ProductIdentity;
use serde::{Deserialize, Serialize};

#[derive(Clone, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProductHello {
    pub protocol_version: u16,
    pub supported_versions: Vec<u16>,
    pub product: ProductIdentity,
    pub pid: u32,
    pub token: String,
}

impl ProductHello {
    pub const HIDDEN_TOKEN: &'static str = "<hidden>";
}

impl fmt::Debug for ProductHello {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("ProductHello")
            .field("protocol_version", &self.protocol_version)
            .field("supported_versions", &self.supported_versions)
            .field("product", &self.product)
            .field("pid", &self.pid)
            .field("token", &Self::HIDDEN_TOKEN)
            .finish()
    }
}
