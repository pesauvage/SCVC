//! The player pipeline (SPEC §9, task B4): shortcut → controller → choice of
//! the target → serialized command queue → backends → OSD and tray.
//!
//! # Threads
//! - The **main thread** only forwards shortcut events
//!   ([`Player::send`]): the handler must return at once.
//! - The **controller** thread (`scvc-controller`, [`controller`]) owns the
//!   state: last target, volume machine, title wait, last error. It never
//!   does I/O: it waits on one channel with `recv_timeout` until its next
//!   deadline (volume debounce, title refresh, discovery retry).
//! - The **worker** thread (`scvc-commands`, [`crate::control::queue`]) owns
//!   the backends and runs one [`executor::Command`] at a time; each result
//!   goes back to the controller's channel, tagged with its target.
//!
//! # An action
//! 1. The key reaches the controller as [`Msg::Action`].
//! 2. Unless a volume burst holds the target, the controller asks the worker
//!    for a snapshot of the players (each Sonos group's transport state, the
//!    local app's player state: ~15–50 ms) and keeps the actions that come
//!    meanwhile.
//! 3. [`crate::control::target::select`] chooses the target; the actions go
//!    to the volume machine or straight to the queue. A Sonos topology older
//!    than 30 s is re-read behind them, so that the action does not wait.
//! 4. The outcomes come back: OSD, tray header, error line, and after Next or
//!    Previous the title refreshes (~400 ms, 1 s, 2 s).
//!
//! The Sonos are discovered at startup on the worker, then again when a
//! speaker stops answering. A failed discovery (network down, speakers not
//! answering, Local Network permission refused) keeps the known groups and
//! runs again after 5 s, 15 s, 60 s, then every minute until one works; when
//! it failed at once (the network is down), also before each action, which
//! then costs a few ms. Meanwhile the groups are not read: an action meant
//! for one says « Sonos injoignable » (SPEC §4 *Sonos*). Nothing runs in the
//! background while the Sonos answer.

mod backends;
mod controller;
mod executor;

use std::io;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use tauri::menu::{Menu, MenuItem};
use tauri::{AppHandle, Wry};
use tracing::{error, warn};

use crate::config::Config;
use crate::control::queue::CommandQueue;
use crate::osd::{self, OsdContent, Shown};
use crate::shortcuts::Action;
use backends::{LazySonos, LocalSpotifyApp};
use controller::{Controller, Port};
use executor::{Command, Done, PlayerExecutor};

pub use controller::SEARCHING;

/// Prefix of the tray's error line.
const ERROR_PREFIX: &str = "Erreur : ";

/// What the controller's channel carries.
enum Msg {
    Action(Action),
    Done(Done),
}

/// The tray menu lines the controller updates.
pub struct TrayLines {
    pub menu: Menu<Wry>,
    /// « Arc Ultra + One (Sonos) · 45 % » (SPEC §6).
    pub header: MenuItem<Wry>,
    /// Not in the menu until an error comes (SPEC §5).
    pub error: MenuItem<Wry>,
}

/// Sends actions to the controller. Cheap to clone.
#[derive(Clone)]
pub struct Player {
    tx: Sender<Msg>,
    ready: Arc<Ready>,
}

impl Player {
    /// Hands an action to the controller; returns at once.
    pub fn send(&self, action: Action) {
        if self.tx.send(Msg::Action(action)).is_err() {
            error!("the player controller is gone, {action} dropped");
        }
    }

    /// Waits until the first players are known (startup discovery done), at
    /// most `timeout`. Returns whether they are.
    pub fn wait_ready(&self, timeout: Duration) -> bool {
        let done = self.ready.done.lock().unwrap_or_else(PoisonError::into_inner);
        let (done, _) = self
            .ready
            .wake
            .wait_timeout_while(done, timeout, |done| !*done)
            .unwrap_or_else(PoisonError::into_inner);
        *done
    }
}

#[derive(Default)]
struct Ready {
    done: Mutex<bool>,
    wake: Condvar,
}

/// Starts the worker and the controller threads.
pub fn start(app: &AppHandle, config: &Config, tray: TrayLines) -> io::Result<Player> {
    let (tx, rx) = mpsc::channel();
    let reply = tx.clone();
    let sonos = config.sonos_enabled.then(|| LazySonos::new(config.sonos_hosts.clone()));
    let executor = PlayerExecutor::new(LocalSpotifyApp, sonos, move |done| {
        let _ = reply.send(Msg::Done(done));
    });
    let (queue, _worker) = CommandQueue::spawn(executor)?;
    let ready = Arc::new(Ready::default());
    let port = AppPort {
        app: app.clone(),
        queue,
        tray,
        error_shown: false,
        ready: Arc::clone(&ready),
    };
    let controller = Controller::new(port, config.volume_step, config.sonos_enabled, Instant::now());
    thread::Builder::new()
        .name("scvc-controller".into())
        .spawn(move || run(controller, rx))?;
    Ok(Player { tx, ready })
}

/// The controller's loop (`control/mod.rs`): messages, and ticks at the
/// deadlines.
fn run<P: Port>(mut controller: Controller<P>, inbox: Receiver<Msg>) {
    controller.start(Instant::now());
    loop {
        let msg = match controller.deadline() {
            Some(at) => inbox.recv_timeout(at.saturating_duration_since(Instant::now())),
            None => inbox.recv().map_err(|_| RecvTimeoutError::Disconnected),
        };
        match msg {
            Ok(Msg::Action(action)) => controller.on_action(action, Instant::now()),
            Ok(Msg::Done(done)) => controller.on_done(done, Instant::now()),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        // Also under a stream of messages, so a held key cannot starve it.
        let now = Instant::now();
        if controller.deadline().is_some_and(|at| at <= now) {
            controller.tick(now);
        }
    }
}

/// The real outputs: the worker's queue, the OSD and the tray menu.
struct AppPort {
    app: AppHandle,
    queue: CommandQueue<Command>,
    tray: TrayLines,
    error_shown: bool,
    ready: Arc<Ready>,
}

impl AppPort {
    /// Menu changes run on the main thread, without waiting for it.
    fn on_main(&self, change: impl FnOnce() + Send + 'static) {
        if let Err(e) = self.app.run_on_main_thread(change) {
            warn!("cannot update the tray menu: {e}");
        }
    }
}

impl Port for AppPort {
    fn submit(&mut self, command: Command) {
        if !self.queue.submit(command) {
            error!("the command worker is gone");
        }
    }

    fn show(&mut self, content: OsdContent) -> Shown {
        osd::show(&self.app, content)
    }

    fn set_header(&mut self, text: String) {
        let header = self.tray.header.clone();
        self.on_main(move || {
            if let Err(e) = header.set_text(text) {
                warn!("cannot update the tray header: {e}");
            }
        });
    }

    fn set_error(&mut self, text: Option<String>) {
        let menu = self.tray.menu.clone();
        let item = self.tray.error.clone();
        let was_shown = std::mem::replace(&mut self.error_shown, text.is_some());
        self.on_main(move || {
            let result = match text {
                Some(text) => item
                    .set_text(format!("{ERROR_PREFIX}{text}"))
                    .and_then(|()| if was_shown { Ok(()) } else { menu.prepend(&item) }),
                None if was_shown => menu.remove(&item),
                None => Ok(()),
            };
            if let Err(e) = result {
                warn!("cannot update the tray error line: {e}");
            }
        });
    }

    fn ready(&mut self) {
        *self.ready.done.lock().unwrap_or_else(PoisonError::into_inner) = true;
        self.ready.wake.notify_all();
    }
}
