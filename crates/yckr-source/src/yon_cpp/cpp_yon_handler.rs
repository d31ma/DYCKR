use std::path::PathBuf;
use yckr_core::cpp_file::CppFile;

pub struct CppYonHandler {
    pub path: PathBuf,
    pub file: CppFile,
    pub source: String,
}
