use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};

use tachyon_contracts::CONTRACTS;

struct RepositoryPolicy;

impl RepositoryPolicy {
    const SCHEMA_FILE: &'static str = "schema.json";

    fn repository_root() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .nth(2)
            .map_or_else(
                || PathBuf::from(env!("CARGO_MANIFEST_DIR")),
                Path::to_path_buf,
            )
    }

    fn schema_files(root: &Path) -> Result<Vec<PathBuf>, std::io::Error> {
        let mut found = Vec::new();
        let mut pending = vec![root.to_path_buf()];
        while let Some(folder) = pending.pop() {
            for entry in fs::read_dir(&folder)? {
                let path = entry?.path();
                if path.is_dir() {
                    pending.push(path);
                } else if path.file_name().and_then(|name| name.to_str()) == Some(Self::SCHEMA_FILE)
                {
                    found.push(path);
                }
            }
        }
        found.sort();
        Ok(found)
    }

    fn contract_name(schema: &Path) -> Option<&str> {
        schema
            .ancestors()
            .nth(2)
            .and_then(Path::file_name)
            .and_then(|name| name.to_str())
    }
}

#[test]
fn schema_directories_and_registry_cannot_drift() -> Result<(), Box<dyn std::error::Error>> {
    let root = RepositoryPolicy::repository_root();
    let schemas = RepositoryPolicy::schema_files(&root.join("api"))?;
    let on_disk = schemas
        .iter()
        .filter_map(|path| RepositoryPolicy::contract_name(path))
        .collect::<BTreeSet<_>>();
    let registered = CONTRACTS
        .iter()
        .map(|contract| contract.name)
        .collect::<BTreeSet<_>>();
    assert_eq!(on_disk, registered);
    Ok(())
}
