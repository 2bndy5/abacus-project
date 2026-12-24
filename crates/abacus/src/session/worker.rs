//! Calculating without holding up the window.

use super::{Job, Mistake, Outcome, calculate};

#[cfg(not(target_arch = "wasm32"))]
pub use threaded::Worker;
#[cfg(target_arch = "wasm32")]
pub use waiting::Worker;

/// What a mistake says after a fault.
pub(super) const FAULT: &str = "This could not be calculated, because of a fault in Abacus";

/// Something that can be worked out away from the window.
pub trait Work: Send + 'static {
    /// What comes of it.
    type Outcome: Send + 'static;

    /// Does some of the work. Returns the outcome once all is done.
    fn work(&mut self) -> Option<Self::Outcome>;

    /// Whether it can stop halfway when there is a newer job.
    fn is_optional(&self) -> bool;

    /// What to say after a fault, if anything.
    fn failed(&mut self) -> Option<Self::Outcome>;
}

impl Work for Job {
    type Outcome = Outcome;

    fn work(&mut self) -> Option<Outcome> {
        Some(calculate(self))
    }

    fn is_optional(&self) -> bool {
        false
    }

    fn failed(&mut self) -> Option<Outcome> {
        Some(Outcome {
            id: self.id,
            result: Err(Mistake {
                message: FAULT.into(),
                span: None,
            }),
            converted: None,
        })
    }
}

/// What came of one step.
enum Step<O> {
    Again,
    Done(Option<O>),
}

/// Does some of a job, whatever happens.
fn step<J: Work>(job: &mut J) -> Step<J::Outcome> {
    let attempt = std::panic::AssertUnwindSafe(|| job.work());
    match std::panic::catch_unwind(attempt) {
        Ok(None) => Step::Again,
        Ok(outcome) => Step::Done(outcome),
        Err(_) => Step::Done(job.failed()),
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod threaded {
    use super::{Step, Work, step};
    use std::sync::mpsc::{Receiver, Sender, channel};
    use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
    use std::thread;

    const STACK: usize = 2 << 20;

    /// A slow calculation that is no longer wanted runs on. So many can go on side by side.
    const MOST_THREADS: usize = 4;

    /// Threads that calculate the newest job. Jobs that are replaced before their turn are
    /// dropped.
    pub struct Worker<J: Work> {
        waiting: Arc<Waiting<J>>,
        sender: Sender<J::Outcome>,
        outcomes: Receiver<J::Outcome>,
        wake: Arc<dyn Fn() + Send + Sync>,
    }

    struct Waiting<J> {
        next: Mutex<Next<J>>,
        changed: Condvar,
    }

    struct Next<J> {
        job: Option<J>,
        /// How many threads there are, and how many of them have nothing to do.
        threads: usize,
        idle: usize,
        is_over: bool,
    }

    impl<J: Work> Waiting<J> {
        fn new() -> Self {
            Self {
                next: Mutex::new(Next {
                    job: None,
                    threads: 0,
                    idle: 0,
                    is_over: false,
                }),
                changed: Condvar::new(),
            }
        }

        /// Works on a job until it is done, or until a newer one makes it useless.
        fn run(&self, mut job: J) -> Option<J::Outcome> {
            loop {
                if let Step::Done(outcome) = step(&mut job) {
                    return outcome;
                }
                if job.is_optional() {
                    let next = self.lock();
                    if next.job.is_some() || next.is_over {
                        return None;
                    }
                }
            }
        }

        fn lock(&self) -> MutexGuard<'_, Next<J>> {
            self.next.lock().unwrap_or_else(PoisonError::into_inner)
        }

        /// Waits for a job. `None` means that the window is gone.
        fn take(&self) -> Option<J> {
            let mut next = self.lock();
            next.idle += 1;
            loop {
                if next.is_over {
                    return None;
                }
                if let Some(job) = next.job.take() {
                    next.idle -= 1;
                    return Some(job);
                }
                let changed = self.changed.wait(next);
                next = changed.unwrap_or_else(PoisonError::into_inner);
            }
        }
    }

    impl<J: Work> Worker<J> {
        /// Prepares the calculations. They call `wake` whenever there is something to receive.
        pub fn new(wake: impl Fn() + Send + Sync + 'static) -> Self {
            let (sender, outcomes) = channel();
            Self {
                waiting: Arc::new(Waiting::new()),
                sender,
                outcomes,
                wake: Arc::new(wake),
            }
        }

        /// Asks for a calculation, instead of any that has not started yet.
        pub fn send(&self, job: J) {
            let mut next = self.waiting.lock();
            next.job = Some(job);
            if next.idle == 0 && next.threads < MOST_THREADS && self.start_thread() {
                next.threads += 1;
            }
            if next.threads == 0 {
                // No thread could be started.
                let job = next.job.take();
                drop(next);
                // The other end lives in `self`.
                if let Some(outcome) = job.and_then(|job| self.waiting.run(job)) {
                    let _ = self.sender.send(outcome);
                }
                return;
            }
            drop(next);
            self.waiting.changed.notify_one();
        }

        fn start_thread(&self) -> bool {
            let (jobs, answers) = (self.waiting.clone(), self.sender.clone());
            let wake = self.wake.clone();
            let thread = thread::Builder::new().name("calculation".into());
            let started = thread.stack_size(STACK).spawn(move || {
                while let Some(job) = jobs.take() {
                    let Some(outcome) = jobs.run(job) else {
                        continue;
                    };
                    if answers.send(outcome).is_err() {
                        return;
                    }
                    wake();
                }
            });
            started.is_ok()
        }

        /// Takes the next outcome, if there is one.
        pub fn receive(&self) -> Option<J::Outcome> {
            self.outcomes.try_recv().ok()
        }
    }

    impl<J: Work> Drop for Worker<J> {
        fn drop(&mut self) {
            self.waiting.lock().is_over = true;
            self.waiting.changed.notify_all();
        }
    }
}

#[cfg(target_arch = "wasm32")]
mod waiting {
    use super::{Step, Work, step};
    use std::cell::RefCell;

    /// Browsers have no thread for this, so a job is worked on whenever its outcome is asked for.
    pub struct Worker<J: Work> {
        jobs: RefCell<Jobs<J>>,
        wake: Box<dyn Fn()>,
    }

    struct Jobs<J> {
        now: Option<J>,
        next: Option<J>,
    }

    impl<J: Work> Worker<J> {
        /// Prepares for calculations. They call `wake` while there is more to do.
        pub fn new(wake: impl Fn() + Send + Sync + 'static) -> Self {
            Self {
                jobs: RefCell::new(Jobs {
                    now: None,
                    next: None,
                }),
                wake: Box::new(wake),
            }
        }

        /// Asks for a calculation, instead of any that has not started yet.
        pub fn send(&self, job: J) {
            let mut jobs = self.jobs.borrow_mut();
            if jobs.now.as_ref().is_some_and(Work::is_optional) {
                jobs.now = None;
            }
            jobs.next = Some(job);
            (self.wake)();
        }

        /// Does one step. Returns the outcome if that was the last one.
        pub fn receive(&self) -> Option<J::Outcome> {
            let mut jobs = self.jobs.borrow_mut();
            let mut now = jobs.now.take().or_else(|| jobs.next.take())?;
            let outcome = match step(&mut now) {
                Step::Again => {
                    jobs.now = Some(now);
                    None
                }
                Step::Done(outcome) => outcome,
            };
            if jobs.now.is_some() || jobs.next.is_some() {
                (self.wake)();
            }
            outcome
        }
    }
}
