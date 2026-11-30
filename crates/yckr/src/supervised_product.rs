use std::path::PathBuf;

pub struct SupervisedProduct {
    pub name: &'static str,
    pub binary: PathBuf,
    pub arguments: Vec<String>,
    pub version: String,
    pub checksum: String,
    pub quiet: bool,
    pub restarts: bool,
}
