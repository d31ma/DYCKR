use std::process::ExitCode;
use std::time::Duration;

use tachyon_contracts::{
    LauncherFlags, LauncherMessage, LauncherShutdown, ProductEvent, ProductName, ProductState,
};
use tokio::net::TcpListener;
use tokio::sync::watch;
use tokio::time::Instant;

use crate::control_connection::ControlConnection;
use crate::control_message::ControlMessage;
use crate::control_token::ControlToken;
use crate::product_exit::ProductExit;
use crate::product_process::ProductProcess;
use crate::restart_policy::RestartPolicy;
use crate::run_end::RunEnd;
use crate::started::Started;
use crate::status_lines::StatusLines;
use crate::status_poll::StatusPoll;
use crate::stop_signal::StopSignal;
use crate::supervised_product::SupervisedProduct;
use crate::supervisor_hooks::SupervisorHooks;

pub struct Supervisor {
    product: SupervisedProduct,
    lines: StatusLines,
    restarts: RestartPolicy,
    port: Option<u16>,
    ready: Option<watch::Sender<Option<String>>>,
    external_stop: Option<watch::Receiver<bool>>,
}

impl Supervisor {
    const LOOPBACK: &'static str = "127.0.0.1:0";
    const STOP_WAIT: Duration = Duration::from_millis(
        LauncherShutdown::GRACE_MS as u64 + LauncherShutdown::KILL_AFTER_GRACE_MS as u64,
    );

    pub fn run(product: SupervisedProduct) -> ExitCode {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build();
        runtime.map_or_else(
            |error| Self::fail(&format!("cannot start the supervisor: {error}")),
            |runtime| {
                let supervisor = Self::new(product, SupervisorHooks::default());
                ExitCode::from(runtime.block_on(supervisor.supervise()))
            },
        )
    }

    pub fn new(product: SupervisedProduct, hooks: SupervisorHooks) -> Self {
        let lines = StatusLines::new(product.name, product.quiet);
        Self {
            product,
            lines,
            restarts: RestartPolicy::new(),
            port: None,
            ready: hooks.ready,
            external_stop: hooks.stop,
        }
    }

    pub async fn supervise(mut self) -> u8 {
        let setup = Self::setup(self.external_stop.take()).await;
        let (listener, mut stop) = match setup {
            Ok(setup) => setup,
            Err(message) => return Self::report(&message),
        };
        self.lines.running(
            &self.product.version,
            &self.product.checksum,
            &self.product.binary,
        );
        loop {
            let end = self.one_run(&listener, &mut stop).await;
            if let Some(code) = self.after(end, &mut stop).await {
                return code;
            }
        }
    }

    async fn setup(
        external_stop: Option<watch::Receiver<bool>>,
    ) -> Result<(TcpListener, StopSignal), String> {
        let listener = TcpListener::bind(Self::LOOPBACK)
            .await
            .map_err(|error| format!("cannot open the control address: {error}"))?;
        let stop = StopSignal::listen(external_stop)?;
        Ok((listener, stop))
    }

    async fn after(&mut self, end: RunEnd, stop: &mut StopSignal) -> Option<u8> {
        match end {
            RunEnd::Stopped(exit) => Some(exit.code),
            RunEnd::FailedStart(message) => Some(Self::report(&message)),
            RunEnd::Exited {
                exit,
                was_ready,
                ran_for,
            } => self.after_exit(exit, was_ready, ran_for, stop).await,
        }
    }

    async fn after_exit(
        &mut self,
        exit: ProductExit,
        was_ready: bool,
        ran_for: Duration,
        stop: &mut StopSignal,
    ) -> Option<u8> {
        if Self::ends_launcher(exit, was_ready, self.product.restarts) {
            return Some(exit.code);
        }
        let delay = self
            .restarts
            .after_crash(std::time::Instant::now(), ran_for);
        self.wait_or_stop(exit, delay, stop).await
    }

    fn ends_launcher(exit: ProductExit, was_ready: bool, restarts: bool) -> bool {
        [
            exit.is_success(),
            exit.stopped_by_user,
            !was_ready,
            !restarts,
        ]
        .contains(&true)
    }

    async fn wait_or_stop(
        &self,
        exit: ProductExit,
        delay: Option<Duration>,
        stop: &mut StopSignal,
    ) -> Option<u8> {
        let Some(delay) = delay else {
            self.lines.give_up(exit);
            return Some(exit.code);
        };
        self.lines.restart(exit, delay);
        tokio::select! {
            () = tokio::time::sleep(delay) => None,
            () = stop.received() => Some(exit.code),
        }
    }

    async fn one_run(&mut self, listener: &TcpListener, stop: &mut StopSignal) -> RunEnd {
        let started = Instant::now();
        let token = match ControlToken::fresh() {
            Ok(token) => token,
            Err(message) => return RunEnd::FailedStart(message),
        };
        let arguments = self.arguments(listener);
        let (child, sink) = match ProductProcess::spawn(&self.product.binary, &arguments) {
            Ok(spawned) => spawned,
            Err(message) => return RunEnd::FailedStart(message),
        };
        let mut process = match ProductProcess::start(child, sink, &token).await {
            Ok(Started::Running(process)) => *process,
            Ok(Started::ExitedEarly(exit)) => return Self::exited(exit, false, started),
            Err(message) => return RunEnd::FailedStart(message),
        };
        let until = started + ControlConnection::START_LIMIT;
        let accepted = tokio::select! {
            accepted = ControlConnection::accept(listener, &token, until) => accepted,
            exit = process.exited() => return Self::exited(exit, false, started),
            () = stop.received() => return RunEnd::Stopped(process.stop_within(Self::STOP_WAIT).await),
        };
        drop(token);
        match accepted {
            Ok((connection, hello)) => {
                self.lines.hello(&hello);
                self.watch(&mut process, connection, stop, started).await
            }
            Err(message) => {
                let _ = process.stop_within(Self::STOP_WAIT).await;
                RunEnd::FailedStart(message)
            }
        }
    }

    async fn watch(
        &mut self,
        process: &mut ProductProcess,
        connection: ControlConnection,
        stop: &mut StopSignal,
        started: Instant,
    ) -> RunEnd {
        let mut connection = Some(connection);
        let mut poll = StatusPoll::new();
        let mut ticker = tokio::time::interval(StatusPoll::INTERVAL);
        let mut was_ready = false;
        loop {
            let deadline = poll.deadline();
            tokio::select! {
                exit = process.exited() => return Self::exited(exit, was_ready, started),
                () = stop.received() => return RunEnd::Stopped(Self::stop_product(process, connection.as_mut()).await),
                message = Self::next_message(connection.as_mut()) => {
                    was_ready |= self.handle(message, &mut connection, &mut poll).await;
                }
                _ = ticker.tick() => Self::poll(connection.as_mut(), &mut poll).await,
                () = Self::sleep_until(deadline) => {
                    poll.expire();
                    self.lines.silent();
                }
            }
        }
    }

    fn exited(exit: ProductExit, was_ready: bool, started: Instant) -> RunEnd {
        RunEnd::Exited {
            exit,
            was_ready,
            ran_for: started.elapsed(),
        }
    }

    async fn stop_product(
        process: &mut ProductProcess,
        connection: Option<&mut ControlConnection>,
    ) -> ProductExit {
        Self::send_shutdown(connection).await;
        process.stop_within(Self::STOP_WAIT).await
    }

    async fn send_shutdown(connection: Option<&mut ControlConnection>) {
        if let Some(connection) = connection {
            let _ = connection
                .send(&LauncherMessage::Shutdown(LauncherShutdown::v1()))
                .await;
        }
    }

    async fn next_message(connection: Option<&mut ControlConnection>) -> ControlMessage {
        let Some(connection) = connection else {
            return std::future::pending().await;
        };
        match connection.receive().await {
            Some(Ok(message)) => ControlMessage::Message(message),
            Some(Err(failure)) => ControlMessage::Failure(failure),
            None => ControlMessage::Closed,
        }
    }

    async fn sleep_until(deadline: Option<Instant>) {
        match deadline {
            Some(deadline) => tokio::time::sleep_until(deadline).await,
            None => std::future::pending().await,
        }
    }

    async fn poll(connection: Option<&mut ControlConnection>, poll: &mut StatusPoll) {
        if let Some(connection) = connection {
            let request = LauncherMessage::Request(poll.request());
            let _ = connection.send(&request).await;
        }
    }

    async fn handle(
        &mut self,
        message: ControlMessage,
        connection: &mut Option<ControlConnection>,
        poll: &mut StatusPoll,
    ) -> bool {
        match message {
            ControlMessage::Message(message) => self.handle_message(message, poll),
            ControlMessage::Failure(failure) => {
                Self::answer_failure(connection.as_mut(), &failure.to_error()).await;
                false
            }
            ControlMessage::Closed => {
                *connection = None;
                self.lines.closed();
                false
            }
        }
    }

    fn handle_message(&mut self, message: LauncherMessage, poll: &mut StatusPoll) -> bool {
        match message {
            LauncherMessage::Event(event) => self.handle_event(&event),
            LauncherMessage::Response(response) => {
                let answered = poll.answered(Some(&response.request_id));
                self.handle_status(answered, &response.output)
            }
            LauncherMessage::Error(error) => {
                let _ = poll.answered(error.request_id.as_deref());
                false
            }
            _ => false,
        }
    }

    fn handle_event(&mut self, event: &ProductEvent) -> bool {
        self.learn_port(event);
        self.lines.event(event);
        self.announce_ready(event);
        Self::is_ready(event.state)
    }

    fn announce_ready(&self, event: &ProductEvent) {
        let address = event.address.clone().unwrap_or_default();
        if let (Some(ready), true) = (&self.ready, Self::is_ready(event.state)) {
            ready.send_replace(Some(address));
        }
    }

    fn handle_status(&mut self, answered: bool, status: &tachyon_contracts::ProductStatus) -> bool {
        if !answered {
            return false;
        }
        self.lines.status(status);
        Self::is_ready(status.state)
    }

    async fn answer_failure(
        connection: Option<&mut ControlConnection>,
        error: &tachyon_contracts::LauncherError,
    ) {
        if let Some(connection) = connection {
            let _ = connection
                .send(&LauncherMessage::Error(error.clone()))
                .await;
        }
    }

    fn is_ready(state: ProductState) -> bool {
        matches!(state, ProductState::Ready | ProductState::Serving)
    }

    fn learn_port(&mut self, event: &ProductEvent) {
        let port = event.address.as_deref().and_then(Self::port_of);
        if self.product.name == ProductName::KYCKR && port.is_some() {
            self.port = port;
        }
    }

    fn port_of(address: &str) -> Option<u16> {
        address.rsplit(':').next()?.parse().ok()
    }

    fn arguments(&self, listener: &TcpListener) -> Vec<String> {
        let mut arguments = self.product.arguments.clone();
        arguments.push(String::from(LauncherFlags::CONTROL));
        arguments.push(Self::control_address(listener));
        arguments.extend(self.same_port());
        arguments
    }

    fn same_port(&self) -> Vec<String> {
        let given = self
            .product
            .arguments
            .iter()
            .any(|argument| argument == LauncherFlags::PORT);
        match (given, self.port) {
            (false, Some(port)) => vec![String::from(LauncherFlags::PORT), port.to_string()],
            _ => Vec::new(),
        }
    }

    fn control_address(listener: &TcpListener) -> String {
        listener
            .local_addr()
            .map(|address| address.to_string())
            .unwrap_or_default()
    }

    fn fail(message: &str) -> ExitCode {
        ExitCode::from(Self::report(message))
    }

    fn report(message: &str) -> u8 {
        eprintln!("yckr: {message}");
        1
    }
}
