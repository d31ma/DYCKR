use serde::{Deserialize, Serialize};
use tachyon_contracts::{ProductName, ProductState};

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BackendStatus {
    pub product: ProductName,
    pub version: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    pub state: ProductState,
    pub since_ms: u64,
}

#[cfg(test)]
#[allow(clippy::expect_used)]
mod tests {
    use super::BackendStatus;
    use tachyon_contracts::{ProductName, ProductState};

    #[test]
    fn the_status_reply_has_the_contract_shape() {
        let status = BackendStatus {
            product: ProductName::Kyckr,
            version: String::from("26.48.1"),
            commit: Some(String::from("def5678")),
            state: ProductState::Serving,
            since_ms: 1_500,
        };
        let value = serde_json::to_value(&status).expect("json");
        assert_eq!(
            value,
            serde_json::json!({
                "product": "kyckr",
                "version": "26.48.1",
                "commit": "def5678",
                "state": "serving",
                "since_ms": 1500
            })
        );
        assert_eq!(
            serde_json::from_value::<BackendStatus>(value).expect("read"),
            status
        );
    }
}
