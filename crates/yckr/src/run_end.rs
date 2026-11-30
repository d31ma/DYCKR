use std::time::Duration;

use crate::product_exit::ProductExit;

pub enum RunEnd {
    Stopped(ProductExit),
    Exited {
        exit: ProductExit,
        was_ready: bool,
        ran_for: Duration,
    },
    FailedStart(String),
}
