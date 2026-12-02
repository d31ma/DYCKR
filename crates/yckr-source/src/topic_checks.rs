use crate::Failure;
use crate::annotation_rules::AnnotationRulesExt;
use std::path::Path;
use yckr_core::failure::{diagnostic, source_span};
use yckr_core::realm::Realm;
use yckr_core::topics::Topics;

pub fn check(path: &Path, source: &str, declared: &[String]) -> Result<(), Failure> {
    let markers = Topics::markers(source);
    let Some(first) = markers.first() else {
        return Ok(());
    };
    if let Some(refusal) = refusal(path) {
        return Err(refused(path, source, first.start, &refusal));
    }
    let is_javascript = path.extension().is_some_and(|extension| extension == "js");
    if !is_javascript && !Topics::in_models_folder(path) {
        return Err(Topics::failure(
            path,
            source,
            first.start,
            "Topic goes on a model in a models folder",
        ));
    }
    for marker in &markers {
        let Some(name) = Topics::next_declared(&source[marker.end..], declared) else {
            return Err(Topics::failure(
                path,
                source,
                marker.start,
                "Topic must be written above a model declaration",
            ));
        };
        if Topics::slug(&name).is_none() {
            return Err(Topics::failure(
                path,
                source,
                marker.start,
                "A Topic model name starts with a capital letter, uses only letters and digits, and is short (its topic name is at most 64 bytes)",
            ));
        }
        Topics::check_access(path, source, marker, &name)?;
    }
    Ok(())
}

fn refusal(path: &Path) -> Option<String> {
    let language = path.extension()?.to_str()?;
    let realm = Realm::of(path)?;
    yckr_core::annotation_rule::AnnotationRules::checked_refusal(
        Topics::ANNOTATION,
        language,
        realm,
    )
}

fn refused(path: &Path, source: &str, at: usize, refusal: &str) -> Failure {
    let portable = path.to_string_lossy().replace('\\', "/");
    Failure::one(diagnostic(
        Failure::yckr_code(Topics::CODE),
        format!("{refusal} ({portable})"),
        None,
        source_span(&portable, at, (at + 1).min(source.len())),
    ))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]

    use super::check;
    use std::path::Path;
    use yckr_core::route_access::RouteAccess;
    use yckr_core::topics::Topics;

    fn declared(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    #[test]
    fn every_language_spelling_names_the_next_model() {
        let cases = [
            "@Topic\n@dataclass\nclass OrderPlaced:\n    customer: Customer\n",
            "@Topic\npublic record OrderPlaced(Customer customer) {}\n",
            "#[Topic]\npub struct OrderPlaced { pub customer: Customer }\n",
            "[Topic]\npublic record OrderPlaced(Customer Customer);\n",
            "// @Topic\ntype OrderPlaced struct { Customer Customer }\n",
            "/** @Topic */\nexport interface OrderPlaced { customer: Customer }\n",
            "/**\n * @Topic\n * @typedef {Object} OrderPlaced\n * @property {Customer} customer\n */\n",
            "#[Topic]\nOrderPlaced = Data.define(:customer)\n",
            "[<Topic>]\ntype OrderPlaced = { Customer: Customer }\n",
            "-- @Topic\n---@class OrderPlaced\n---@field customer Customer\nOrderPlaced = {}\n",
        ];
        for source in cases {
            assert_eq!(
                Topics::named(source, &declared(&["Customer", "OrderPlaced"])),
                vec![String::from("OrderPlaced")],
                "{source}"
            );
        }
    }

    #[test]
    fn a_marker_inside_other_text_is_not_a_topic() {
        let source = "// see @Topic above\nclass OrderPlaced {}\nconst text = \"@Topic\"\n";
        assert!(Topics::named(source, &declared(&["OrderPlaced"])).is_empty());
    }

    #[test]
    fn blanking_keeps_offsets_and_removes_the_marker() {
        for (source, declaration) in [
            (
                "#[Topic]\npub struct OrderPlaced {}\n",
                "pub struct OrderPlaced",
            ),
            (
                "[<Topic>]\ntype OrderPlaced = { Id: string }\n",
                "type OrderPlaced",
            ),
        ] {
            let blanked = Topics::blanked(source);
            assert_eq!(blanked.len(), source.len());
            assert!(!blanked.contains("Topic"));
            assert!(blanked.contains(declaration));
        }
    }

    #[test]
    fn topic_names_become_bounded_slugs() {
        assert_eq!(Topics::slug("OrderPlaced").as_deref(), Some("order-placed"));
        assert_eq!(Topics::slug("Tick2").as_deref(), Some("tick2"));
        assert_eq!(Topics::slug("orderPlaced"), None);
        assert_eq!(Topics::slug("Order_Placed"), None);
        assert_eq!(Topics::slug(&format!("A{}", "b".repeat(64))), None);
    }

    #[test]
    fn a_topic_model_passes_the_models_folder_checks_in_every_language() {
        let cases = [
            (
                "server/models/OrderPlaced.py",
                "from dataclasses import dataclass\n\n@topic\n@public\n@dataclass\nclass OrderPlaced:\n    id: str\n",
            ),
            (
                "server/models/OrderPlaced.java",
                "@Topic\n@SignedIn\npublic record OrderPlaced(String id) {}\n",
            ),
            (
                "server/models/OrderPlaced.kt",
                "@Topic\n@Allow(Admin::class)\ndata class OrderPlaced(val id: String)\n",
            ),
            (
                "server/models/OrderPlaced.cs",
                "[Topic]\n[Allow(typeof(Admin))]\npublic record OrderPlaced(string Id);\n",
            ),
            (
                "server/models/OrderPlaced.rs",
                "#[Topic]\n#[allow(dead_code)]\n#[Public]\npub struct OrderPlaced {\n    pub id: String,\n}\n",
            ),
            (
                "server/models/OrderPlaced.go",
                "package main\n\n// @SignedIn\n// @Topic\ntype OrderPlaced struct {\n\tID string `json:\"id\"`\n}\n",
            ),
            (
                "server/models/OrderPlaced.dart",
                "@Topic\n@Allow(Admin)\nclass OrderPlaced {\n  final String id;\n  OrderPlaced(this.id);\n}\n",
            ),
            (
                "server/models/OrderPlaced.php",
                "<?php\n\n#[Topic]\n#[Allow(Admin::class)]\nclass OrderPlaced\n{\n    public string $id;\n}\n",
            ),
            (
                "server/models/OrderPlaced.ts",
                "/** @Topic */\n/** @SignedIn */\nexport interface OrderPlaced {\n  id: string\n}\n",
            ),
            (
                "server/models/OrderPlaced.rb",
                "#[Topic]\n#[SignedIn]\nOrderPlaced = Data.define(:id)\n",
            ),
            (
                "server/models/OrderPlaced.fs",
                "[<Topic>]\n[<Allow(typeof<Admin>)>]\ntype OrderPlaced = { Id: string }\n",
            ),
            (
                "client/models/OrderPlaced.fs",
                "[<Topic>]\ntype OrderPlaced = { Id: string }\n",
            ),
            (
                "server/models/OrderPlaced.lua",
                "-- @Topic\n-- @Public\n---@class OrderPlaced\n---@field id string\nOrderPlaced = {}\n",
            ),
            (
                "client/models/OrderPlaced.lua",
                "-- @Topic\n---@class OrderPlaced\n---@field id string\nOrderPlaced = {}\n",
            ),
            (
                "client/models/OrderPlaced.py",
                "from dataclasses import dataclass\n\n@topic\n@dataclass\nclass OrderPlaced:\n    id: str\n",
            ),
        ];
        for (path, source) in cases {
            let path = Path::new(path);
            let checked = crate::annotation_layout::validate(path, source);
            assert!(checked.is_ok(), "{path:?}: {checked:?}");
            let extension = path
                .extension()
                .and_then(|value| value.to_str())
                .expect("extension");
            let declared = crate::route_types::ModelTable::declared_names(extension, source);
            assert_eq!(
                Topics::named(source, &declared),
                vec![String::from("OrderPlaced")],
                "{path:?}"
            );
        }
    }

    #[test]
    fn topic_is_refused_outside_a_models_folder_and_without_a_model() {
        let source = "@Topic\n@public\nclass OrderPlaced:\n    id: str\n";
        let models = declared(&["OrderPlaced"]);
        assert!(check(Path::new("server/models/OrderPlaced.py"), source, &models).is_ok());
        let outside = check(Path::new("server/services/Orders.py"), source, &models)
            .expect_err("outside models");
        assert!(format!("{outside:?}").contains("models folder"));
        let alone =
            check(Path::new("server/models/Nothing.py"), "@Topic\n", &[]).expect_err("no model");
        assert!(format!("{alone:?}").contains("above a model declaration"));
        let lower = "@Topic\n@public\nclass orderPlaced:\n    id: str\n";
        assert!(
            check(
                Path::new("server/models/x.py"),
                lower,
                &declared(&["orderPlaced"])
            )
            .is_err()
        );
    }

    fn rule(path: &str, source: &str) -> RouteAccess {
        let extension = Path::new(path)
            .extension()
            .and_then(|value| value.to_str())
            .expect("extension");
        let declared = crate::route_types::ModelTable::declared_names(extension, source);
        let rules = Topics::rules(Path::new(path), source, &declared);
        assert_eq!(rules.len(), 1, "{path}: {rules:?}");
        rules[0].1.clone()
    }

    #[test]
    fn every_yon_language_reads_the_access_rule_next_to_its_topic() {
        let admin = || RouteAccess::Allow(vec![String::from("Admin")]);
        let cases = [
            (
                "server/models/A.py",
                "@topic\n@signed_in\n@dataclass\nclass A:\n    id: str\n",
                RouteAccess::SignedIn,
            ),
            (
                "server/models/A.java",
                "@Allow({Admin.class})\n@Topic\nrecord A(String id) {}\n",
                admin(),
            ),
            (
                "server/models/A.groovy",
                "@Topic\n@Public\nrecord A(String id) {}\n",
                RouteAccess::Public,
            ),
            (
                "server/models/A.kt",
                "@Topic\n@Allow(Admin::class)\ndata class A(val id: String)\n",
                admin(),
            ),
            (
                "server/models/A.cs",
                "[Topic]\n[Allow(typeof(Admin))]\npublic record A(string Id);\n",
                admin(),
            ),
            (
                "server/models/A.fs",
                "[<Topic>]\n[<Allow(typeof<Admin>)>]\ntype A = { Id: string }\n",
                admin(),
            ),
            (
                "server/models/A.rs",
                "#[Topic]\n#[allow(dead_code)]\n#[SignedIn]\npub struct A {\n    pub id: String,\n}\n",
                RouteAccess::SignedIn,
            ),
            (
                "server/models/A.go",
                "package main\n\n// @Topic\n// @Allow(Admin)\ntype A struct {\n\tID string\n}\n",
                admin(),
            ),
            (
                "server/models/A.dart",
                "@Topic\n@SignedIn\nclass A {\n  final String id;\n  A(this.id);\n}\n",
                RouteAccess::SignedIn,
            ),
            (
                "server/models/A.php",
                "<?php\n\n#[Topic]\n#[Allow(Admin::class)]\nclass A\n{\n    public string $id;\n}\n",
                admin(),
            ),
            (
                "server/models/A.ts",
                "/** @Allow(Admin) */\n/** @Topic */\nexport interface A {\n  id: string\n}\n",
                admin(),
            ),
            (
                "server/models/A.js",
                "/**\n * @Topic\n * @Public\n * @typedef {Object} A\n * @property {string} id\n */\nexport {}\n",
                RouteAccess::Public,
            ),
            (
                "server/models/A.rb",
                "# @!attribute [r] id\n#   @return [String]\n#[Topic]\n#[Allow(Admin)]\nA = Data.define(:id)\n",
                admin(),
            ),
            (
                "server/models/A.lua",
                "-- @Topic\n-- @SignedIn\n---@class A\n---@field id string\nA = {}\n",
                RouteAccess::SignedIn,
            ),
        ];
        for (path, source, expected) in cases {
            assert_eq!(rule(path, source), expected, "{path}");
            let checked = crate::annotation_layout::validate(Path::new(path), source);
            assert!(checked.is_ok(), "{path}: {checked:?}");
            let blanked = Topics::blanked(source);
            assert_eq!(blanked.len(), source.len(), "{path}");
            for marker in ["Public", "SignedIn", "signed_in", "Allow("] {
                assert!(!blanked.contains(marker), "{path}: {blanked}");
            }
        }
    }

    #[test]
    fn a_server_topic_without_a_rule_is_refused_in_every_yon_language() {
        let cases = [
            (
                "server/models/A.py",
                "@topic\n@dataclass\nclass A:\n    id: str\n",
            ),
            ("server/models/A.java", "@Topic\nrecord A(String id) {}\n"),
            (
                "server/models/A.rs",
                "#[Topic]\n#[allow(dead_code)]\npub struct A {\n    pub id: String,\n}\n",
            ),
            (
                "server/models/A.go",
                "package main\n\n// @Topic\ntype A struct {\n\tID string\n}\n",
            ),
            (
                "server/models/A.ts",
                "/** @Topic */\nexport interface A {\n  id: string\n}\n",
            ),
            (
                "server/models/A.lua",
                "-- @Topic\n---@class A\n---@field id string\nA = {}\n",
            ),
            ("server/models/A.fs", "[<Topic>]\ntype A = { Id: string }\n"),
            (
                "server/models/A.cs",
                "[Topic]\npublic record A(string Id);\n",
            ),
        ];
        for (path, source) in cases {
            let refused = crate::annotation_layout::validate(Path::new(path), source)
                .expect_err("a topic without a rule");
            let text = refused.to_string();
            assert!(
                text.contains("YC1322") && text.contains("does not say who may read"),
                "{path}: {text}"
            );
        }
    }

    #[test]
    fn a_topic_rule_is_one_rule_with_role_types_and_stays_on_the_server() {
        let models = declared(&["A"]);
        let refused = |path: &str, source: &str| {
            format!(
                "{:?}",
                check(Path::new(path), source, &models).expect_err(path)
            )
        };
        let two = refused(
            "server/models/A.py",
            "@topic\n@public\n@signed_in\nclass A:\n    id: str\n",
        );
        assert!(two.contains("one access rule"), "{two}");
        let argument = refused(
            "server/models/A.java",
            "@Topic\n@Public(Admin.class)\nrecord A(String id) {}\n",
        );
        assert!(argument.contains("take no arguments"), "{argument}");
        let bare = refused(
            "server/models/A.java",
            "@Topic\n@Allow\nrecord A(String id) {}\n",
        );
        assert!(bare.contains("role types"), "{bare}");
        let text = refused(
            "server/models/A.cs",
            "[Topic]\n[Allow(\"Admin\")]\npublic record A(string Id);\n",
        );
        assert!(text.contains("role types"), "{text}");
        let client = refused(
            "client/models/A.py",
            "@topic\n@public\nclass A:\n    id: str\n",
        );
        assert!(
            client.contains("A page cannot decide who reads a topic"),
            "{client}"
        );
        assert!(
            check(
                Path::new("client/models/A.py"),
                "@topic\nclass A:\n    id: str\n",
                &models
            )
            .is_ok()
        );
    }
}
