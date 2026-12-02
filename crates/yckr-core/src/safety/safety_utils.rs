use crate::failure::{Failure, diagnostic, source_span};
use std::path::Path;
use yckr_diagnostics::Diagnostic;

pub struct SafetyUtils;

impl SafetyUtils {
    pub fn each_file<'a>(
        files: impl Iterator<Item = (&'a Path, &'a [u8])>,
        check: impl Fn(&Path, &[u8]) -> Vec<Diagnostic>,
    ) -> Vec<Diagnostic> {
        files.flat_map(|(path, bytes)| check(path, bytes)).collect()
    }

    pub fn portable(path: &Path) -> String {
        path.to_string_lossy().replace('\\', "/")
    }

    pub fn line_at(text: &str, at: usize) -> usize {
        text.get(..at).unwrap_or(text).matches('\n').count() + 1
    }

    pub fn refusal(
        code: u16,
        message: String,
        help: &'static str,
        place: (&str, usize),
    ) -> Diagnostic {
        let (portable, at) = place;
        diagnostic(
            Failure::yckr_code(code),
            message,
            Some(String::from(help)),
            source_span(portable, at, at + 1),
        )
    }
}
