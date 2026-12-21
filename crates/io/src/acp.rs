//! The bridge between the ACP client's tokio world and a front end's executor.
//!
//! `onehand_core::acp::connect` folds its serve loop *into* the stream it
//! returns — the adapter only advances while something polls it, and dropping
//! the stream drops the child process. That is exactly the shape a front end
//! wants, with one catch: the loop underneath is `tokio::process` +
//! `tokio::io`, so polling it requires a tokio reactor. GPUI's executor is
//! smol, and awaiting a tokio I/O future there panics looking for a reactor
//! that was never started; any front end on another executor is the same.
//!
//! So the stream is driven on a tokio runtime of our own and its events are
//! handed across on a plain `futures` channel, which belongs to neither
//! executor. That is the shape every external integration here takes: own your
//! runtime, emit events out, accept requests over a channel.
//!
//! The **request** side needs no bridge: `ReqTx` is an unbounded tokio channel,
//! and unbounded sends never block or touch the reactor, so the UI thread can
//! send a prompt straight into the running adapter.

use futures::channel::{mpsc, oneshot};
use futures::{SinkExt as _, Stream, StreamExt as _};
use onehand_core::acp::{self, AcpEvent};
use onehand_core::config::AgentSpec;
use onehand_core::host::client::HostConn;
use onehand_core::host::copy;
use onehand_core::host::route;
use onehand_core::host::wire::HostSession;
use onehand_core::workspace::HostName;
use std::cell::RefCell;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::Arc;
use std::task::{Context, Poll};
use std::time::Instant;

/// Events buffered between the adapter and the UI before the forwarder waits.
/// Matches the buffer core's own stream uses; a turn that out-runs the UI slows
/// the adapter down rather than growing without bound.
const EVENT_BUFFER: usize = 64;

/// The process-wide tokio runtime every ACP adapter runs on.
///
/// One runtime for the whole process rather than one per session: adapters are
/// I/O-bound and idle most of the time, so per-session runtimes would buy
/// nothing but thread-pool duplication. One per process, held by the front end.
/// What an agent is given to reach onehand's own tools, held by the session
/// that holds the agent for as long as it does. A front end mints its own:
/// where its tools listen is its business.
pub trait Pass {
    /// The `mcpServers` entries that hand an agent this pass.
    fn servers(&self) -> Vec<serde_json::Value>;
}

pub struct AcpRuntime<P> {
    rt: Arc<tokio::runtime::Runtime>,
    /// Mints the pass each agent started here is given.
    mint: fn() -> P,
    /// At most one adapter started ahead of the session that will use it. See
    /// [`AcpRuntime::warm`].
    ///
    /// `RefCell` because this is reached through a shared global that every
    /// caller reads immutably; the alternative is threading mutable access to
    /// that global through `ChatSession::spawn`, which has no other reason to
    /// want it. Borrows are taken and dropped inside single methods here, so
    /// there is no path that holds one across a call.
    warm: RefCell<Option<Warm<P>>>,
}

/// An adapter that is already booting for a session nobody has minted yet.
struct Warm<P> {
    /// The agent it runs, nameless: see [`Warm::matches`].
    spec: AgentSpec,
    cwd: PathBuf,
    events: Events,
    /// What its agent's proxy to onehand's tools speaks for, handed to the
    /// session that claims it.
    token: P,
    /// When its process was started, which is when the agent read what it
    /// loads at start — not when a session came to adopt it.
    started: Instant,
}

impl<P> Warm<P> {
    /// Whether this parked adapter is the one `spec` in `cwd` would have
    /// spawned. Compared by what was *executed* rather than by the agent's
    /// name: renaming an agent does not change the process, and two agents
    /// pointed at one command are interchangeable to the adapter.
    fn matches(&self, spec: &AgentSpec, cwd: &PathBuf) -> bool {
        self.spec == nameless(spec) && &self.cwd == cwd
    }
}

/// `spec` without its name, which is everything that decides the process.
fn nameless(spec: &AgentSpec) -> AgentSpec {
    AgentSpec {
        name: String::new(),
        ..spec.clone()
    }
}

impl<P: Pass> AcpRuntime<P> {
    /// A runtime whose agents are each given a pass from `mint`.
    pub fn new(mint: fn() -> P) -> std::io::Result<Self> {
        let rt = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .thread_name("onehand-acp")
            .build()?;
        Ok(Self::on(Arc::new(rt), mint))
    }

    /// [`Self::new`], on a runtime others run on too: a test process makes
    /// hundreds of these, and each runtime of its own holds four files open.
    pub fn on(rt: Arc<tokio::runtime::Runtime>, mint: fn() -> P) -> Self {
        Self {
            rt,
            mint,
            warm: RefCell::new(None),
        }
    }

    /// Start `spec` against `cwd` now, and park it for the session that has not
    /// been asked for yet.
    ///
    /// Bringing an agent up is expensive in a way none of it is our work: the
    /// package manager resolves the adapter, node boots, and the agent's own
    /// SDK reads its settings and starts whatever tool servers it was
    /// configured with. Measured together that is seconds, and every one of
    /// them is spent *after* the user asks for a session — so the wait lands on
    /// the one action that has to feel immediate.
    ///
    /// Doing it early works because the handshake needs nothing from the user:
    /// a project root is all `session/new` takes, and the root is chosen long
    /// before the session is. The events it produces meanwhile queue in the
    /// channel and are drained in order by whichever session claims it, so a
    /// claimed adapter is indistinguishable from one spawned on the spot.
    ///
    /// Idempotent: asking again for an adapter already parked keeps the one
    /// that has had time to boot. Asking for a *different* one drops the old,
    /// which kills its process — the point is to hold one spare, not a pool.
    pub fn warm(&self, spec: &AgentSpec, cwd: PathBuf) {
        if self
            .warm
            .borrow()
            .as_ref()
            .is_some_and(|w| w.matches(spec, &cwd))
        {
            return;
        }
        let token = (self.mint)();
        let events = self.start(
            spec,
            cwd.clone(),
            acp::Opening::Fresh,
            token.servers(),
            Vec::new(),
        );
        *self.warm.borrow_mut() = Some(Warm {
            spec: nameless(spec),
            cwd,
            events,
            token,
            started: Instant::now(),
        });
    }

    /// Drop the parked adapter, killing its process.
    ///
    /// Called when the next session is no longer the likely next action, so an
    /// agent nobody is going to talk to does not sit there holding a node
    /// process and whatever tool servers it started.
    pub fn drop_warm(&self) {
        self.warm.borrow_mut().take();
    }

    /// Spawn an adapter for `spec` and return its event stream.
    ///
    /// Dropping the returned events tears the whole thing down: the forwarder
    /// hears it at once, even from an agent with nothing to say, drops the
    /// stream, and core's `connect` kills the child. So a caller holds them for
    /// exactly as long as it wants the agent alive — there is no separate
    /// shutdown to remember.
    ///
    /// Also handed back: when the adapter was started. For one spawned here
    /// that is now; for a parked one it is when it was parked, since an agent
    /// reads what it loads at start and a change made while it sat parked is
    /// one it has not seen.
    pub fn connect(
        &self,
        spec: &AgentSpec,
        cwd: PathBuf,
        opening: acp::Opening,
        dirs: Vec<PathBuf>,
    ) -> (Events, Instant, P) {
        if takes_warm(&opening, &dirs)
            && let Some(warm) = self
                .warm
                .borrow_mut()
                .take_if(|warm| warm.matches(spec, &cwd))
        {
            return (warm.events, warm.started, warm.token);
        }
        let token = (self.mint)();
        let events = self.start(spec, cwd, opening, token.servers(), dirs);
        (events, Instant::now(), token)
    }

    /// Spawn an adapter for a look at what it offers, never the parked one:
    /// it is brought up as far as its session and dropped, so it must not
    /// take the spare a session is about to claim.
    pub fn probe(&self, spec: &AgentSpec, cwd: PathBuf) -> Events {
        // No session will hold it, so its agent is given no way to onehand.
        self.start(spec, cwd, acp::Opening::Fresh, Vec::new(), Vec::new())
    }

    /// Run `work` on this runtime: what must poll tokio I/O and cannot on a
    /// front end's own executor.
    pub fn spawn(&self, work: impl std::future::Future<Output = ()> + Send + 'static) {
        self.rt.spawn(work);
    }

    /// This runtime, for a blocking call off the UI thread to poll its tokio
    /// I/O on: a host's disk is read through it.
    pub fn handle(&self) -> tokio::runtime::Handle {
        self.rt.handle().clone()
    }

    /// A host session's events, read as a local session's are; beside them,
    /// the host session's id once it is known, for the pane to keep.
    ///
    /// Nothing of the laptop's launch runs: the agent is started on the host,
    /// by what the host finds on its own `PATH`, and without this machine's
    /// variables.
    ///
    /// Every watch keeps this machine's copy of the session's journal, and
    /// starts from where that copy ends.
    pub fn host_events(
        &self,
        conn: HostConn,
        host: HostName,
        start: HostStart,
    ) -> (Events, oneshot::Receiver<HostSession>) {
        let (rx, mut tx, alive) = events();
        let (told, session) = oneshot::channel();
        self.rt.spawn(async move {
            let id = match start {
                HostStart::Watch(id) => id,
                // ponytail: not raced against the events being dropped: the
                // open is sent to the host on its first poll, and the host
                // starts the agent whatever happens here after. An open
                // abandoned mid-way costs one idle agent on the host, still
                // listed and attachable again; a cancel call on the host
                // would stop it.
                HostStart::Open { cwd, spec, opening } => match conn.open(cwd, spec, opening).await
                {
                    Ok(id) => id,
                    Err(e) => {
                        let _ = tx.send(AcpEvent::Disconnected(e.to_string())).await;
                        return;
                    }
                },
            };
            let _ = told.send(id.clone());
            // Opened afresh for each watch: a copy held across watches would
            // keep a stale idea of where it ends.
            let copy = copy::Copy::open(&copy::copies_dir(), &host, &id);
            forward(conn.watch(&id, Some(copy)), tx, alive).await;
        });
        (rx, session)
    }

    /// Spawn an adapter and forward its events, with no reference to the parked
    /// one either way.
    fn start(
        &self,
        spec: &AgentSpec,
        cwd: PathBuf,
        opening: acp::Opening,
        mcp_servers: Vec<serde_json::Value>,
        dirs: Vec<PathBuf>,
    ) -> Events {
        let (rx, mut tx, alive) = events();
        // A built-in agent whose binary is gone starts nothing and says so on
        // the stream its session already reads, as any other failed start does.
        let launch = spec.launch(std::env::var_os("PATH").as_deref());

        self.rt.spawn(async move {
            let mut launch = match launch {
                Ok(launch) => launch,
                Err(why) => {
                    let _ = tx.send(AcpEvent::Disconnected(why)).await;
                    return;
                }
            };
            // The shims first on the agent's PATH and its terminals', so a
            // build command it runs reaches onehand. Only here, on this
            // machine: an agent on a host builds where it is.
            // In front of the PATH the agent's own settings give it, or else
            // of onehand's.
            let own = launch.env.iter().rposition(|(k, _)| k == "PATH");
            let base = match own {
                Some(at) => Some(std::ffi::OsString::from(&launch.env[at].1)),
                None => std::env::var_os("PATH"),
            };
            let path = tokio::task::spawn_blocking(move || {
                route::shim::agent_path_blocking(base.as_deref())
            })
            .await
            .ok()
            .flatten();
            let mut term_env = Vec::new();
            let mut routes = None;
            if let Some(routing) = path {
                routes = Some(acp::Routes {
                    programs: routing.programs,
                    host_of: route::bypass::host_of(cwd.clone()),
                });
                let path = routing.path.to_string_lossy().into_owned();
                match own {
                    Some(at) => launch.env[at].1 = path.clone(),
                    None => launch.env.push(("PATH".to_string(), path.clone())),
                }
                term_env.push(("PATH".to_string(), path));
            }
            let opts = acp::SessionOpts {
                cwd,
                opening,
                mcp_servers,
                dirs,
                term_env,
                routes,
            };
            forward(acp::connect(launch, opts), tx, alive).await;
        });

        rx
    }
}

pub use onehand_core::host::session::HostStart;

/// Whether a session opening this way may take the parked adapter.
///
/// That adapter has already been through `session/new` on a fresh
/// conversation with nothing but its folder: a resume or a fork names another
/// conversation, and a session with further folders to write needs them in
/// its `session/new`, so either would be handed the wrong process. It stays
/// parked for whoever wants a plain new conversation instead.
fn takes_warm(opening: &acp::Opening, dirs: &[PathBuf]) -> bool {
    *opening == acp::Opening::Fresh && dirs.is_empty()
}

/// An adapter's events, as the UI reads them. Dropping them is what ends the
/// adapter: the forwarder notices at once and drops core's stream.
pub struct Events {
    rx: mpsc::Receiver<AcpEvent>,
    /// Held only to be dropped with the events, which the forwarder hears.
    _held: oneshot::Receiver<()>,
}

impl Events {
    /// Events read off `rx`, for a session driven by something other than an
    /// adapter: a test, or a stand-in.
    pub fn from_channel(rx: mpsc::Receiver<AcpEvent>) -> Self {
        let (_, held) = oneshot::channel();
        Self { rx, _held: held }
    }
}

impl Stream for Events {
    type Item = AcpEvent;

    fn poll_next(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<Option<AcpEvent>> {
        self.rx.poll_next_unpin(cx)
    }
}

/// Events that say only that `why` ended them, for a session that never
/// reached an agent.
pub fn ended(why: String) -> Events {
    let (rx, mut tx, _alive) = events();
    // A fresh channel has room, so this one send never waits.
    let _ = tx.try_send(AcpEvent::Disconnected(why));
    rx
}

/// Events that end at once, saying nothing: for a session that says why
/// itself.
pub fn silent() -> Events {
    events().0
}

/// A new pair: the events the UI holds, and the forwarder's two ends.
fn events() -> (Events, mpsc::Sender<AcpEvent>, oneshot::Sender<()>) {
    let (tx, rx) = mpsc::channel(EVENT_BUFFER);
    let (alive, held) = oneshot::channel();
    (Events { rx, _held: held }, tx, alive)
}

/// Hand `stream`'s events to `tx` until either side ends.
///
/// **The UI letting go ends it at once**, not at the next event: a closed
/// session's agent is usually idle, and an idle agent says nothing, so a
/// forwarder that only noticed a failed send would keep the stream, and with
/// it the adapter's whole process group, alive for as long as onehand runs.
/// `alive` hears the events dropped.
async fn forward(
    stream: impl Stream<Item = AcpEvent>,
    mut tx: mpsc::Sender<AcpEvent>,
    mut alive: oneshot::Sender<()>,
) {
    use futures::future::{Either, select};
    futures::pin_mut!(stream);
    loop {
        let event = match select(alive.cancellation(), stream.next()).await {
            Either::Left(_) | Either::Right((None, _)) => return,
            Either::Right((Some(event), _)) => event,
        };
        match select(alive.cancellation(), tx.send(event)).await {
            Either::Left(_) | Either::Right((Err(_), _)) => return,
            Either::Right((Ok(()), _)) => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{events, forward, takes_warm};
    use futures::StreamExt as _;
    use onehand_core::acp::{AcpEvent, Opening};
    use std::path::PathBuf;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::time::Duration;

    #[test]
    fn a_session_with_folders_never_takes_the_warm_adapter() {
        assert!(takes_warm(&Opening::Fresh, &[]));
        assert!(!takes_warm(&Opening::Fresh, &[PathBuf::from("/run")]));
        assert!(!takes_warm(&Opening::Resume("s".into()), &[]));
    }

    /// Set once the stream it is moved into is dropped, as core's stream
    /// ends its adapter when dropped.
    struct Dropped(Arc<AtomicBool>);

    impl Drop for Dropped {
        fn drop(&mut self) {
            self.0.store(true, Ordering::SeqCst);
        }
    }

    /// **An adapter with nothing to say is still let go.** A session closed
    /// while its agent is idle drops the events; the forwarder must drop the
    /// stream then, not at an event that never comes.
    #[test]
    fn the_forwarder_lets_go_once_nobody_holds_the_events() {
        let rt = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .unwrap();
        let gone = Arc::new(AtomicBool::new(false));
        let guard = Dropped(gone.clone());
        let silent = futures::stream::pending::<AcpEvent>().map(move |event| {
            let _ = &guard;
            event
        });
        let (held, tx, alive) = events();
        rt.block_on(async move {
            let task = tokio::spawn(forward(silent, tx, alive));
            tokio::time::sleep(Duration::from_millis(20)).await;
            drop(held);
            tokio::time::timeout(Duration::from_secs(1), task)
                .await
                .expect("the forwarder kept an idle adapter after its events were dropped")
                .unwrap();
        });
        assert!(gone.load(Ordering::SeqCst));
    }
}
