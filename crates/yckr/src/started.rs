use crate::product_exit::ProductExit;
use crate::product_process::ProductProcess;

pub enum Started {
    Running(Box<ProductProcess>),
    ExitedEarly(ProductExit),
}
