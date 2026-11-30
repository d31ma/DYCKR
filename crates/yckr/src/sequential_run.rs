use std::process::{Command, ExitCode};

use crate::product_exit::ProductExit;
use crate::supervised_product::SupervisedProduct;
use crate::version_line::VersionLine;

pub struct SequentialRun;

impl SequentialRun {
    pub fn run(products: [&SupervisedProduct; 2]) -> ExitCode {
        let codes: Vec<u8> = products
            .iter()
            .map(|product| Self::run_one(product))
            .collect();
        ExitCode::from(Self::first_failure(&codes))
    }

    fn run_one(product: &SupervisedProduct) -> u8 {
        Self::print_version_line(product);
        let status = Command::new(&product.binary)
            .args(&product.arguments)
            .status();
        status.map_or_else(
            |error| Self::report(product, &error),
            |status| ProductExit::from_status(status).code,
        )
    }

    fn print_version_line(product: &SupervisedProduct) {
        if !product.quiet {
            eprintln!(
                "{}",
                VersionLine::text(
                    product.name,
                    &product.version,
                    &product.checksum,
                    &product.binary
                )
            );
        }
    }

    fn report(product: &SupervisedProduct, error: &std::io::Error) -> u8 {
        eprintln!("yckr: cannot run {}: {error}", product.binary.display());
        1
    }

    fn first_failure(codes: &[u8]) -> u8 {
        codes.iter().copied().find(|code| *code != 0).unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::SequentialRun;

    #[test]
    fn the_first_failing_code_wins() {
        assert_eq!(SequentialRun::first_failure(&[0, 3]), 3);
        assert_eq!(SequentialRun::first_failure(&[4, 3]), 4);
        assert_eq!(SequentialRun::first_failure(&[0, 0]), 0);
    }
}
