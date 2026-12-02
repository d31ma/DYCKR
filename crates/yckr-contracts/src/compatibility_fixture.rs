#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct CompatibilityFixture {
    pub contract: &'static str,
    pub major_version: u8,
    pub name: &'static str,
    pub accepted: bool,
    pub document: &'static str,
}

macro_rules! fixture {
    ($contract:literal, $version:literal, $name:literal, $accepted:literal) => {
        CompatibilityFixture {
            contract: $contract,
            major_version: $version,
            name: $name,
            accepted: $accepted,
            document: include_str!(concat!(
                "../api/",
                $contract,
                "/v",
                $version,
                "/fixtures/",
                $name,
                ".json"
            )),
        }
    };
}

impl CompatibilityFixture {
    pub const ALL: [Self; 10] = [
        fixture!("diagnostics", 2, "accepted-every-prefix", true),
        fixture!("diagnostics", 2, "rejected-old-ty-code", false),
        fixture!("diagnostics", 2, "rejected-contract-version-1", false),
        fixture!("handler-protocol", 2, "accepted-check-rejected", true),
        fixture!("handler-protocol", 2, "rejected-old-ty-code", false),
        fixture!("handler-protocol", 2, "rejected-protocol-version-1", false),
        fixture!("hot-update", 2, "accepted-diagnostics-every-prefix", true),
        fixture!("hot-update", 2, "rejected-diagnostics-old-ty-code", false),
        fixture!(
            "hot-update",
            2,
            "rejected-diagnostics-contract-version-1",
            false
        ),
        fixture!("hot-update", 2, "rejected-contract-version-1", false),
    ];

    #[must_use]
    pub fn find(contract: &str, name: &str) -> Option<&'static Self> {
        Self::ALL
            .iter()
            .find(|fixture| fixture.is_named(contract, name))
    }

    fn is_named(&self, contract: &str, name: &str) -> bool {
        (self.contract, self.name) == (contract, name)
    }
}
