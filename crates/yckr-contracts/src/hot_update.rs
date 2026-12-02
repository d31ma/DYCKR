use crate::HotUpdateKind;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct HotUpdate {
    pub contract_version: u8,
    pub sequence: u64,
    pub kind: HotUpdateKind,
    pub build_id: Option<String>,
    pub paths: Vec<String>,
    pub boundaries: Vec<String>,
    pub diagnostics: Option<yckr_diagnostics::DiagnosticReport>,
}

impl HotUpdate {
    pub const CONTRACT_VERSION: u8 = 2;

    #[must_use]
    pub const fn v2(
        sequence: u64,
        kind: HotUpdateKind,
        build_id: Option<String>,
        paths: Vec<String>,
        boundaries: Vec<String>,
        diagnostics: Option<yckr_diagnostics::DiagnosticReport>,
    ) -> Self {
        Self {
            contract_version: Self::CONTRACT_VERSION,
            sequence,
            kind,
            build_id,
            paths,
            boundaries,
            diagnostics,
        }
    }
}
