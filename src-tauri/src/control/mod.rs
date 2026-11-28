//! Player control logic, backend-agnostic and without I/O (SPEC §1 *Cible des
//! commandes*, §4 *File de commandes* and *Volume ±*).
//!
//! - [`target`]: which player receives the next command;
//! - [`volume`]: the volume ± state machine of one target;
//! - [`queue`]: the serialized command queue and its worker thread.
//!
//! # How the integration drives them
//!
//! Two threads, so that the OSD never waits for a player:
//!
//! - the **controller** owns the state (the last target piloted, the volume
//!   target and its [`volume::VolumeMachine`], the latest
//!   [`target::Players`]) and never does I/O. It waits on one channel with
//!   `recv_timeout` until `machine.deadline()`, and calls `machine.tick(now)`
//!   on timeout;
//! - the **worker** ([`queue::CommandQueue`]) runs player calls one at a
//!   time, on the backends it owns, and posts each result back to the
//!   controller's channel, tagged with its target.
//!
//! The controller's channel receives the key presses (shortcut handler and
//! software repeat), the worker's results, and the periodic state refresh
//! (players for [`target::select`], volume for
//! [`volume::VolumeMachine::poll`]).
//!
//! Volume + / Volume −:
//! 1. if the machine is idle, choose the target with [`target::select`]; if
//!    it changed, start a new `VolumeMachine::new(target.volume_mode())`.
//!    During a burst the target does not change;
//! 2. call `machine.press(now, ±step)` and carry out the
//!    [`volume::Effect`]s in order:
//!    `ShowVolume`, `ShowWaiting` and `ShowError` go to the OSD (main
//!    thread); `Read` and `Write` are submitted to the queue for the target;
//!    `ArmTimer` needs nothing when the loop waits on `deadline()`;
//! 3. feed the results back (`read_ok`, `read_failed`, `write_ok`,
//!    `write_failed`) and carry out their effects the same way. A result for
//!    another target than the machine's is dropped.
//!
//! Play / Pause, Next, Previous: choose the target with [`target::select`]
//! and submit the command. Every action sets the last target piloted to its
//! target (memory only, §1).
//!
//! [`target::select`] works on the `Players` it is given: refreshing them
//! before an action (through the queue) or using the latest poll is the
//! integration's trade-off between freshness and latency.
//!
//! Errors: the controller keeps the last error message for the tray, and
//! clears it at the next successful result (§5 *Quand l'OSD est désactivé*).
//!
//! `tests::controller_loop` below is a minimal working loop.

pub mod queue;
pub mod target;
pub mod volume;

#[cfg(test)]
mod tests {
    use super::queue::{CommandQueue, Executor};
    use super::target::{select, Players, SonosGroup, Target, TransportState};
    use super::volume::{Effect, VolumeMachine, VolumeWrite};
    use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
    use std::thread;
    use std::time::{Duration, Instant};

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum Command {
        ReadVolume(Target),
        WriteVolume(Target, VolumeWrite),
    }

    enum Msg {
        Press(i32),
        Read(Target, Result<u8, String>),
        Wrote(Target, Result<Option<u8>, String>),
        Stop,
    }

    /// A Sonos group at `volume`, answering at once.
    struct FakePlayer {
        volume: u8,
        reply: Sender<Msg>,
        log: Sender<Command>,
    }

    impl Executor for FakePlayer {
        type Command = Command;

        fn execute(&mut self, command: Command) {
            let _ = self.log.send(command.clone());
            let msg = match command {
                Command::ReadVolume(t) => Msg::Read(t, Ok(self.volume)),
                Command::WriteVolume(t, VolumeWrite::Relative { delta, .. }) => {
                    self.volume = (i32::from(self.volume) + delta).clamp(0, 100) as u8;
                    Msg::Wrote(t, Ok(Some(self.volume)))
                }
                Command::WriteVolume(t, VolumeWrite::Absolute(v)) => {
                    self.volume = v;
                    Msg::Wrote(t, Ok(None))
                }
            };
            let _ = self.reply.send(msg);
        }
    }

    /// The controller, as the integration would write it (volume only).
    fn controller(rx: Receiver<Msg>, queue: CommandQueue<Command>, players: Players, osd: Sender<Effect>) {
        let mut last: Option<Target> = None;
        let mut volume: Option<(Target, VolumeMachine)> = None;
        loop {
            let deadline = volume.as_ref().and_then(|(_, m)| m.deadline());
            let msg = match deadline {
                Some(at) => rx.recv_timeout(at.saturating_duration_since(Instant::now())),
                None => rx.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            let now = Instant::now();
            let (target, effects) = match msg {
                Ok(Msg::Stop) | Err(RecvTimeoutError::Disconnected) => return,
                Err(RecvTimeoutError::Timeout) => match volume.as_mut() {
                    Some((t, m)) => (t.clone(), m.tick(now)),
                    None => continue,
                },
                Ok(Msg::Press(delta)) => {
                    if volume.as_ref().is_none_or(|(_, m)| m.is_idle()) {
                        let Some(chosen) = select(&players, last.as_ref()) else {
                            continue; // OSD « Aucun lecteur trouvé »
                        };
                        if volume.as_ref().is_none_or(|(t, _)| *t != chosen.target) {
                            let machine = VolumeMachine::new(chosen.target.volume_mode());
                            volume = Some((chosen.target, machine));
                        }
                    }
                    let (t, m) = volume.as_mut().expect("a volume target");
                    last = Some(t.clone());
                    (t.clone(), m.press(now, delta))
                }
                Ok(Msg::Read(t, result)) => match volume.as_mut() {
                    Some((current, m)) if *current == t => match result {
                        Ok(v) => (t, m.read_ok(now, v)),
                        Err(_) => (t, m.read_failed(now)),
                    },
                    _ => continue,
                },
                Ok(Msg::Wrote(t, result)) => match volume.as_mut() {
                    Some((current, m)) if *current == t => match result {
                        Ok(v) => (t, m.write_ok(now, v)),
                        Err(_) => (t, m.write_failed(now)),
                    },
                    _ => continue,
                },
            };
            for effect in effects {
                match effect {
                    Effect::Read => assert!(queue.submit(Command::ReadVolume(target.clone()))),
                    Effect::Write(w) => assert!(queue.submit(Command::WriteVolume(target.clone(), w))),
                    Effect::ArmTimer(_) => {} // the loop waits on deadline()
                    shown => osd.send(shown).unwrap(),
                }
            }
        }
    }

    #[test]
    fn controller_loop() {
        let arc = Target::Sonos("RINCON_ARC".into());
        let players = Players {
            sonos: vec![SonosGroup {
                coordinator: "RINCON_ARC".into(),
                name: "Arc Ultra + One".into(),
                state: TransportState::Playing,
                has_source: true,
            }],
            ..Players::default()
        };
        let (to_controller, inbox) = mpsc::channel();
        let (log_tx, log) = mpsc::channel();
        let (osd_tx, osd) = mpsc::channel();
        let player = FakePlayer { volume: 40, reply: to_controller.clone(), log: log_tx };
        let (queue, worker) = CommandQueue::spawn(player).unwrap();
        let control = thread::spawn(move || controller(inbox, queue, players, osd_tx));

        // Three quick presses: one read (first use), then one write.
        for _ in 0..3 {
            to_controller.send(Msg::Press(5)).unwrap();
        }
        let wait = Duration::from_secs(5);
        assert_eq!(log.recv_timeout(wait).unwrap(), Command::ReadVolume(arc.clone()));
        assert_eq!(
            log.recv_timeout(wait).unwrap(),
            Command::WriteVolume(arc.clone(), VolumeWrite::Relative { snapshot: true, delta: 15 })
        );

        to_controller.send(Msg::Stop).unwrap();
        control.join().unwrap();
        worker.join().unwrap();
        assert!(log.try_recv().is_err(), "nothing else was sent");
        // The OSD waited for the read, then showed 55.
        let shown: Vec<Effect> = osd.try_iter().collect();
        assert_eq!(shown.first(), Some(&Effect::ShowWaiting));
        assert_eq!(shown.last(), Some(&Effect::ShowVolume(55)));
    }
}
