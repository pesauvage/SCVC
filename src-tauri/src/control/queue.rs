//! The serialized command queue (SPEC §4 *File de commandes*): every player
//! command, to Spotify as to the Sonos, runs on one worker thread, in
//! submission order. The Spotify API does not order concurrent requests.
//!
//! The worker owns the [`Executor`] (the backends), so they are only ever
//! used from that thread. Results go back however the executor chooses,
//! typically a channel to the controller ([`super`]).

use std::io;
use std::sync::mpsc::{self, Sender};
use std::thread::{self, JoinHandle};

const THREAD_NAME: &str = "tinydial-commands";

/// Runs player commands on the worker thread. The integration implements it
/// over the real backends.
pub trait Executor: Send + 'static {
    type Command: Send + 'static;

    /// Runs one command to completion. Commands never overlap.
    fn execute(&mut self, command: Self::Command);
}

/// Submits commands to the worker. Cheap to clone, one per producer thread.
/// The worker stops once every handle is dropped and the queue is drained.
pub struct CommandQueue<C> {
    sender: Sender<C>,
}

impl<C> Clone for CommandQueue<C> {
    fn clone(&self) -> Self {
        Self { sender: self.sender.clone() }
    }
}

impl<C: Send + 'static> CommandQueue<C> {
    /// Starts the worker thread, which owns `executor`.
    pub fn spawn<E>(mut executor: E) -> io::Result<(Self, JoinHandle<()>)>
    where
        E: Executor<Command = C>,
    {
        let (sender, receiver) = mpsc::channel::<C>();
        let worker = thread::Builder::new().name(THREAD_NAME.into()).spawn(move || {
            for command in receiver {
                executor.execute(command);
            }
        })?;
        Ok((Self { sender }, worker))
    }

    /// Queues a command behind those already submitted. Returns `false` if
    /// the worker is gone (its executor panicked).
    #[must_use]
    pub fn submit(&self, command: C) -> bool {
        self.sender.send(command).is_ok()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};
    use std::thread::ThreadId;
    use std::time::Duration;

    /// Records each command with the thread that ran it; odd commands are slow.
    struct Recorder(Arc<Mutex<Vec<(u32, ThreadId)>>>);

    impl Executor for Recorder {
        type Command = u32;

        fn execute(&mut self, command: u32) {
            if command % 2 == 1 {
                thread::sleep(Duration::from_millis(2));
            }
            self.0.lock().unwrap().push((command, thread::current().id()));
        }
    }

    #[test]
    fn commands_run_in_order_on_one_worker_thread() {
        let log = Arc::new(Mutex::new(Vec::new()));
        let (queue, worker) = CommandQueue::spawn(Recorder(log.clone())).unwrap();
        let other = queue.clone();
        for n in 0..20 {
            // Alternate producers: order is submission order, whoever submits.
            let q = if n % 2 == 0 { &queue } else { &other };
            assert!(q.submit(n));
        }
        drop(queue);
        drop(other);
        worker.join().unwrap();

        let log = log.lock().unwrap();
        let order: Vec<u32> = log.iter().map(|(n, _)| *n).collect();
        assert_eq!(order, (0..20).collect::<Vec<_>>());
        let worker_thread = log[0].1;
        assert_ne!(worker_thread, thread::current().id());
        assert!(log.iter().all(|(_, t)| *t == worker_thread));
    }

    #[test]
    fn commands_from_several_threads_never_overlap() {
        struct Exclusive {
            busy: Arc<Mutex<bool>>,
            done: Arc<Mutex<u32>>,
        }
        impl Executor for Exclusive {
            type Command = ();
            fn execute(&mut self, _: ()) {
                assert!(!std::mem::replace(&mut *self.busy.lock().unwrap(), true));
                thread::sleep(Duration::from_micros(200));
                *self.busy.lock().unwrap() = false;
                *self.done.lock().unwrap() += 1;
            }
        }

        let done = Arc::new(Mutex::new(0));
        let executor = Exclusive { busy: Arc::new(Mutex::new(false)), done: done.clone() };
        let (queue, worker) = CommandQueue::spawn(executor).unwrap();
        let producers: Vec<_> = (0..4)
            .map(|_| {
                let q = queue.clone();
                thread::spawn(move || (0..10).all(|_| q.submit(())))
            })
            .collect();
        drop(queue);
        for p in producers {
            assert!(p.join().unwrap());
        }
        worker.join().unwrap();
        assert_eq!(*done.lock().unwrap(), 40);
    }
}
