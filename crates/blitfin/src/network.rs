//! Where network requests run, which is not the same place in a program and in a page.

pub(crate) use there::{Network, blocking, sleep};

use futures::future::{Either, select};
use std::{pin::pin, time::Duration};

/// How long a server is waited for when it is first asked who it is. One that is there
/// answers at once. An address nothing answers at leaves a request waiting for as long as
/// the system likes, minutes on a phone, and whoever is signing in with nothing to see.
pub(crate) const FIRST_ANSWER_WITHIN: Duration = Duration::from_secs(15);

/// `asking`, given up after `time` as a request that reached nobody is. For what runs
/// where requests do ([`Network::run`]).
pub(crate) async fn within<T>(
    time: Duration,
    asking: impl Future<Output = Result<T, String>>,
) -> Result<T, String> {
    match select(pin!(asking), pin!(sleep(time))).await {
        Either::Left((answer, _)) => answer,
        Either::Right(_) => {
            Err(jellyfin::Error::Network("no answer in time".to_owned()).to_string())
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod there {
    use std::{
        sync::{Arc, Mutex, PoisonError},
        time::Duration,
    };
    use tokio::task::JoinHandle;

    /// Where network requests run. The HTTP client needs a tokio runtime, and GPUI's executors
    /// are not one, so the program keeps a small runtime of its own (plan D5) and hands
    /// requests over. Cloning gives another handle to the same runtime.
    #[derive(Clone)]
    pub(crate) struct Network(Arc<NetworkThreads>);

    struct NetworkThreads {
        runtime: tokio::runtime::Runtime,
        /// Reports on their way to the server, so that quitting can wait for the last one.
        sending: Mutex<Vec<JoinHandle<()>>>,
    }

    impl Network {
        pub(crate) fn new() -> Result<Self, String> {
            let runtime = tokio::runtime::Builder::new_multi_thread()
                .worker_threads(2)
                .thread_name("network")
                .enable_all()
                .build()
                .map_err(|error| format!("network threads: {error}"))?;
            Ok(Self(Arc::new(NetworkThreads {
                runtime,
                sending: Mutex::new(Vec::new()),
            })))
        }

        /// Runs `request` on the network threads. The result can be awaited from any executor.
        pub(crate) fn run<T, F>(
            &self,
            request: F,
        ) -> impl Future<Output = Result<T, String>> + use<T, F>
        where
            T: Send + 'static,
            F: Future<Output = Result<T, String>> + Send + 'static,
        {
            let running = self.0.runtime.spawn(request);
            async move {
                running
                    .await
                    .map_err(|error| format!("network task: {error}"))?
            }
        }

        /// Sends something nobody waits for an answer to.
        pub(crate) fn send(&self, report: impl Future<Output = ()> + Send + 'static) {
            let mut sending = self
                .0
                .sending
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            sending.retain(|report| !report.is_finished());
            sending.push(self.0.runtime.spawn(report));
        }

        /// Starts something that goes on until it ends by itself. Not among what
        /// [`Network::finish`] waits for.
        pub(crate) fn keep_up(&self, work: impl Future<Output = ()> + Send + 'static) {
            self.0.runtime.spawn(work);
        }

        /// Waits, at most `patience`, for what [`Network::send`] started. Blocks: for quitting
        /// only.
        pub(crate) fn finish(&self, patience: Duration) {
            let sending = std::mem::take(
                &mut *self
                    .0
                    .sending
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner),
            );
            self.0.runtime.block_on(async {
                let all = async {
                    for report in sending {
                        // A report that panicked has nothing more to wait for.
                        let _ = report.await;
                    }
                };
                // Out of patience means quitting without the server knowing; it finds out by
                // itself.
                let _ = tokio::time::timeout(patience, all).await;
            });
        }
    }

    /// For what runs on the network threads: lets time pass.
    pub(crate) use tokio::time::sleep;

    /// For what runs on the network threads: does `work`, which may wait for a disk, out of
    /// their way.
    pub(crate) async fn blocking<T: Send + 'static>(
        work: impl FnOnce() -> Result<T, String> + Send + 'static,
    ) -> Result<T, String> {
        tokio::task::spawn_blocking(work)
            .await
            .map_err(|problem| problem.to_string())?
    }
}

#[cfg(target_arch = "wasm32")]
mod there {
    use std::time::Duration;

    /// A page has one thread, and its browser does the requests. Nothing is handed anywhere:
    /// what is asked runs where it is awaited.
    #[derive(Clone)]
    pub(crate) struct Network;

    impl Network {
        pub(crate) fn new() -> Result<Self, String> {
            Ok(Self)
        }

        pub(crate) fn run<T, F: Future<Output = Result<T, String>>>(&self, request: F) -> F {
            request
        }

        /// Sends something nobody waits for an answer to.
        pub(crate) fn send(&self, report: impl Future<Output = ()> + 'static) {
            wasm_bindgen_futures::spawn_local(report);
        }

        /// Starts something that goes on until it ends by itself.
        pub(crate) fn keep_up(&self, work: impl Future<Output = ()> + 'static) {
            wasm_bindgen_futures::spawn_local(work);
        }

        /// A page that is being closed cannot wait for anything. What was on its way may not
        /// arrive; the server finds out by itself.
        pub(crate) fn finish(&self, _: Duration) {}
    }

    /// Lets time pass.
    pub(crate) async fn sleep(time: Duration) {
        let waited = js_sys::Promise::new(&mut |done, _| {
            let millis = i32::try_from(time.as_millis()).unwrap_or(i32::MAX);
            if let Some(window) = web_sys::window() {
                let _ = window.set_timeout_with_callback_and_timeout_and_arguments_0(&done, millis);
            }
        });
        let _ = wasm_bindgen_futures::JsFuture::from(waited).await;
    }

    /// Nothing a page does waits for a disk.
    pub(crate) async fn blocking<T>(work: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
        work()
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;

    #[test]
    fn a_server_that_does_not_answer_is_given_up_on_in_time() {
        let network = Network::new().unwrap();
        let never = std::future::pending::<Result<(), String>>();
        let said = network.run(within(Duration::from_millis(20), never));
        let said = futures::executor::block_on(said).unwrap_err();
        // As a request that reached nobody says it, which the screens word from.
        assert!(said.starts_with("could not reach the server"), "{said}");

        let at_once = within(Duration::from_secs(60), async { Ok::<_, String>(7) });
        assert_eq!(futures::executor::block_on(network.run(at_once)), Ok(7));
    }
}
