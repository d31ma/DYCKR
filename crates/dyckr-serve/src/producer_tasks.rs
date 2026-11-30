use crate::producer_task_state::ProducerTaskState;
use crate::server_drain::ServerDrain;
use std::future::Future;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use tokio::task::JoinSet;
use tokio::time::Interval;
use tokio_util::sync::CancellationToken;

#[derive(Clone)]
pub struct ProducerTasks {
    inner: Arc<Mutex<ProducerTaskState>>,
}

impl std::fmt::Debug for ProducerTasks {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let state = self.state();
        formatter
            .debug_struct("ProducerTasks")
            .field("accepting", &state.accepting)
            .field("tasks", &state.tasks.len())
            .finish()
    }
}

impl Default for ProducerTasks {
    fn default() -> Self {
        Self::new()
    }
}

impl ProducerTasks {
    pub const REAP_INTERVAL: Duration = Duration::from_millis(25);

    #[must_use]
    pub fn new() -> Self {
        Self {
            inner: Arc::new(Mutex::new(ProducerTaskState {
                accepting: true,
                tasks: JoinSet::new(),
            })),
        }
    }

    pub fn spawn<F>(&self, task: F) -> bool
    where
        F: Future<Output = ()> + Send + 'static,
    {
        let mut state = self.state();
        Self::reap(&mut state.tasks);
        Self::spawn_when_accepting(&mut state, task)
    }

    pub fn close(&self) {
        self.state().accepting = false;
    }

    #[must_use]
    pub fn take(&self) -> JoinSet<()> {
        let mut state = self.state();
        state.accepting = false;
        std::mem::take(&mut state.tasks)
    }

    pub fn close_and_abort(&self) {
        let mut state = self.state();
        state.accepting = false;
        state.tasks.abort_all();
    }

    pub fn reap_finished(&self) {
        Self::reap(&mut self.state().tasks);
    }

    pub async fn reap_producer_tasks(producers: ProducerTasks, cancellation: CancellationToken) {
        let mut interval = tokio::time::interval(ProducerTasks::REAP_INTERVAL);
        interval.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
        Self::reap_until_cancelled(&producers, &cancellation, &mut interval).await;
    }
    #[cfg(any(test, feature = "test-support"))]
    #[must_use]
    pub fn len(&self) -> usize {
        self.state().tasks.len()
    }

    #[cfg(any(test, feature = "test-support"))]
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.state().tasks.is_empty()
    }

    fn state(&self) -> MutexGuard<'_, ProducerTaskState> {
        self.inner.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn spawn_when_accepting<F>(state: &mut ProducerTaskState, task: F) -> bool
    where
        F: Future<Output = ()> + Send + 'static,
    {
        if !state.accepting {
            return false;
        }
        state.tasks.spawn(task);
        true
    }

    fn reap(tasks: &mut JoinSet<()>) {
        while let Some(result) = tasks.try_join_next() {
            ServerDrain::report_task("response producer", result);
        }
    }

    async fn reap_until_cancelled(
        producers: &ProducerTasks,
        cancellation: &CancellationToken,
        interval: &mut Interval,
    ) {
        while Self::reap_on_tick(producers, cancellation, interval).await {}
    }

    async fn reap_on_tick(
        producers: &ProducerTasks,
        cancellation: &CancellationToken,
        interval: &mut Interval,
    ) -> bool {
        tokio::select! {
            biased;
            () = cancellation.cancelled() => {
                producers.reap_finished();
                false
            }
            _ = interval.tick() => {
                producers.reap_finished();
                true
            }
        }
    }
}
