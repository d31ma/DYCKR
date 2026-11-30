use tokio::sync::watch;

pub struct StopSignal {
    #[cfg(unix)]
    interrupt: tokio::signal::unix::Signal,
    #[cfg(unix)]
    terminate: tokio::signal::unix::Signal,
    external: Option<watch::Receiver<bool>>,
}

impl StopSignal {
    #[cfg(unix)]
    pub fn listen(external: Option<watch::Receiver<bool>>) -> Result<Self, String> {
        use tokio::signal::unix::{SignalKind, signal};
        let interrupt = signal(SignalKind::interrupt()).map_err(Self::failure)?;
        let terminate = signal(SignalKind::terminate()).map_err(Self::failure)?;
        Ok(Self {
            interrupt,
            terminate,
            external,
        })
    }

    #[cfg(not(unix))]
    pub fn listen(external: Option<watch::Receiver<bool>>) -> Result<Self, String> {
        Ok(Self { external })
    }

    #[cfg(unix)]
    pub async fn received(&mut self) {
        tokio::select! {
            _ = self.interrupt.recv() => {}
            _ = self.terminate.recv() => {}
            () = Self::external_stop(self.external.as_mut()) => {}
        }
    }

    #[cfg(not(unix))]
    pub async fn received(&mut self) {
        tokio::select! {
            _ = tokio::signal::ctrl_c() => {}
            () = Self::external_stop(self.external.as_mut()) => {}
        }
    }

    async fn external_stop(external: Option<&mut watch::Receiver<bool>>) {
        let Some(external) = external else {
            return std::future::pending().await;
        };
        if external.wait_for(|stop| *stop).await.is_err() {
            std::future::pending::<()>().await;
        }
    }

    #[cfg(unix)]
    fn failure(error: std::io::Error) -> String {
        format!("cannot listen for stop signals: {error}")
    }
}
