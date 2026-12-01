use crate::product_exit::ProductExit;
use crate::product_process::ProductProcess;

pub enum Started {
    Running(ProductProcess),
    ExitedEarly(ProductExit),
}
