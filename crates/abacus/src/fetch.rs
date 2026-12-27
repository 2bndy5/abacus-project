//! Getting exchange rates from the internet. Nothing else in Abacus goes online.

use crate::session::Source;

#[cfg(not(target_arch = "wasm32"))]
pub use threaded::Online;
#[cfg(target_arch = "wasm32")]
pub use web::Online;

/// After so many seconds, it gives up.
const PATIENCE: u32 = 15;

/// A table as text, or `None` if it could not be fetched.
pub type Answer = (Source, Option<String>);

/// Gets exchange rates.
pub trait Fetch {
    /// Starts to get a table. `wake` is called when there is something to take. Answers to earlier
    /// requests are thrown away.
    fn start(&mut self, source: Source, wake: Box<dyn Fn() + Send + Sync>);

    /// Takes the next answer, if there is one.
    fn take(&mut self) -> Option<Answer>;
}

/// No network at all, as in tests. It never answers.
#[derive(Debug, Default)]
pub struct Offline;

impl Fetch for Offline {
    fn start(&mut self, _: Source, _: Box<dyn Fn() + Send + Sync>) {}

    fn take(&mut self) -> Option<Answer> {
        None
    }
}

#[cfg(not(target_arch = "wasm32"))]
mod threaded {
    use super::{Answer, Fetch, PATIENCE};
    use crate::session::{LONGEST_TABLE, Source};
    use std::panic::UnwindSafe;
    use std::sync::Arc;
    use std::sync::mpsc::{Receiver, Sender, channel};
    use std::{thread, time::Duration};
    use ureq::Agent;
    use ureq::tls::{RootCerts, TlsConfig};

    /// The internet. Each request has a thread of its own, which the window never waits for.
    #[derive(Debug)]
    pub struct Online {
        sender: Sender<(u64, Answer)>,
        answers: Receiver<(u64, Answer)>,
        /// The number of the last request.
        last: u64,
    }

    impl Default for Online {
        fn default() -> Self {
            let (sender, answers) = channel();
            Self {
                sender,
                answers,
                last: 0,
            }
        }
    }

    impl Online {
        /// Prepares requests, but sends none.
        pub fn new() -> Self {
            Self::default()
        }

        /// Runs `get` in a thread.
        pub(super) fn start_with(
            &mut self,
            source: Source,
            wake: Box<dyn Fn() + Send + Sync>,
            get: impl FnOnce() -> Option<String> + Send + UnwindSafe + 'static,
        ) {
            self.last += 1;
            let (number, sender) = (self.last, self.sender.clone());
            let wake: Arc<dyn Fn() + Send + Sync> = wake.into();
            let wake_later = wake.clone();
            let thread = thread::Builder::new().name("exchange rates".into());
            let started = thread.spawn(move || {
                // A fault must not leave the window waiting.
                let text = std::panic::catch_unwind(get);
                if sender
                    .send((number, (source, text.unwrap_or_default())))
                    .is_ok()
                {
                    wake_later();
                }
            });
            if started.is_err() {
                // The other end lives in `self`.
                let _ = self.sender.send((number, (source, None)));
                wake();
            }
        }
    }

    impl Fetch for Online {
        fn start(&mut self, source: Source, wake: Box<dyn Fn() + Send + Sync>) {
            let patience = Duration::from_secs(PATIENCE.into());
            self.start_with(source, wake, move || get(source.url(), true, patience));
        }

        fn take(&mut self) -> Option<Answer> {
            let mut answers = self.answers.try_iter();
            let answer = answers.find(|(number, _)| *number == self.last);
            answer.map(|(_, answer)| answer)
        }
    }

    /// Gets a text. Only tests do so without encryption.
    pub(super) fn get(url: &str, is_encrypted: bool, patience: Duration) -> Option<String> {
        let provider = Arc::new(rustls::crypto::aws_lc_rs::default_provider());
        let tls = TlsConfig::builder()
            .root_certs(RootCerts::PlatformVerifier)
            .unversioned_rustls_crypto_provider(provider);
        let agent = Agent::config_builder()
            .tls_config(tls.build())
            .https_only(is_encrypted)
            .max_redirects(0)
            // Nobody has to know which program asks.
            .user_agent("")
            .timeout_global(Some(patience));
        let mut answer = Agent::from(agent.build()).get(url).call().ok()?;
        if answer.status() != 200 {
            return None;
        }
        let body = answer.body_mut().with_config();
        body.limit(LONGEST_TABLE as u64).read_to_string().ok()
    }
}

#[cfg(target_arch = "wasm32")]
mod web {
    use super::{Answer, Fetch, PATIENCE};
    use crate::session::{LONGEST_TABLE, Source};
    use std::cell::RefCell;
    use std::collections::VecDeque;
    use std::rc::Rc;
    use wasm_bindgen::{JsCast, closure::Closure};
    use wasm_bindgen_futures::{JsFuture, spawn_local};
    use web_sys::js_sys::JsString;
    use web_sys::{
        AbortController, ReferrerPolicy, RequestCache, RequestCredentials, RequestInit,
        RequestRedirect, Response,
    };

    /// The internet, through the browser.
    #[derive(Debug, Default)]
    pub struct Online {
        answers: Rc<RefCell<VecDeque<(u64, Answer)>>>,
        /// The number of the last request.
        last: u64,
    }

    impl Online {
        /// Prepares requests, but sends none.
        pub fn new() -> Self {
            Self::default()
        }
    }

    impl Fetch for Online {
        fn start(&mut self, source: Source, wake: Box<dyn Fn() + Send + Sync>) {
            self.last += 1;
            let (number, answers) = (self.last, self.answers.clone());
            spawn_local(async move {
                let text = get(source.url()).await;
                answers.borrow_mut().push_back((number, (source, text)));
                wake();
            });
        }

        fn take(&mut self) -> Option<Answer> {
            let mut answers = self.answers.borrow_mut();
            let answer = answers.drain(..).find(|(number, _)| *number == self.last);
            answer.map(|(_, answer)| answer)
        }
    }

    async fn get(url: &str) -> Option<String> {
        let window = web_sys::window()?;
        let options = RequestInit::new();
        options.set_credentials(RequestCredentials::Omit);
        options.set_referrer_policy(ReferrerPolicy::NoReferrer);
        options.set_redirect(RequestRedirect::Error);
        // Whoever asks again wants to know what is there now.
        options.set_cache(RequestCache::NoStore);
        // `AbortSignal.timeout` would be shorter, but browsers before 2022 do not have it.
        let controller = AbortController::new().ok()?;
        options.set_signal(Some(&controller.signal()));
        // Once the text is there, giving up does nothing.
        let give_up = Closure::once_into_js(move || controller.abort());
        let patience = i32::try_from(PATIENCE * 1000).unwrap_or(i32::MAX);
        window
            .set_timeout_with_callback_and_timeout_and_arguments_0(
                give_up.unchecked_ref(),
                patience,
            )
            .ok()?;
        let request = window.fetch_with_str_and_init(url, &options);
        let answer = JsFuture::from(request).await.ok()?;
        let answer: Response = answer.dyn_into().ok()?;
        if answer.status() != 200 {
            return None;
        }
        let text = JsFuture::from(answer.text().ok()?).await.ok()?;
        let text: JsString = text.dyn_into().ok()?;
        (text.length() as usize <= LONGEST_TABLE).then(|| text.into())
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::threaded::get;
    use super::*;
    use crate::session::LONGEST_TABLE;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::mpsc::{Receiver, channel};
    use std::thread;
    use std::time::{Duration, Instant};

    const LONG: Duration = Duration::from_secs(10);

    /// Answers one request, and tells what it was.
    fn server(answer: Vec<u8>) -> (String, Receiver<String>) {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = format!("http://{}/rates", listener.local_addr().unwrap());
        let (sender, requests) = channel();
        thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut request = Vec::new();
            let mut byte = [0];
            while !request.ends_with(b"\r\n\r\n") && stream.read(&mut byte).unwrap() > 0 {
                request.push(byte[0]);
            }
            sender.send(String::from_utf8(request).unwrap()).unwrap();
            // The other side may hang up early.
            let _ = stream.write_all(&answer);
        });
        (address, requests)
    }

    fn answer(status: &str, more: &str, body: &[u8]) -> Vec<u8> {
        let length = body.len();
        let head = format!("HTTP/1.1 {status}\r\nContent-Length: {length}\r\n{more}\r\n");
        [head.as_bytes(), body].concat()
    }

    #[test]
    fn a_table_comes_as_text() {
        let (url, requests) = server(answer("200 OK", "", "é 1.0695".as_bytes()));
        assert_eq!(get(&url, false, LONG).unwrap(), "é 1.0695");
        let request = requests.recv().unwrap().to_lowercase();
        assert!(request.starts_with("get /rates http/1.1\r\n"), "{request}");
        for header in ["user-agent", "cookie", "referer", "abacus", "ureq"] {
            assert!(!request.contains(header), "{request}");
        }
    }

    #[test]
    fn only_a_good_answer_counts() {
        let (other, others) = server(answer("200 OK", "", b"elsewhere"));
        let moved = format!("Location: {other}\r\n");
        for bad in [
            answer("404 Not Found", "", b"text"),
            answer("500 Internal Server Error", "", b"text"),
            answer("302 Found", &moved, b"text"),
            answer("204 No Content", "", b""),
            answer("200 OK", "", &vec![b'1'; LONGEST_TABLE + 1]),
            answer("200 OK", "", b"\xff\xfe"),
            // Shorter than it says.
            b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\n\r\ntext".to_vec(),
            b"not http at all\r\n\r\n".to_vec(),
        ] {
            let start = String::from_utf8_lossy(&bad[..bad.len().min(60)]).into_owned();
            let (url, _requests) = server(bad);
            assert!(get(&url, false, LONG).is_none(), "{start}");
        }
        assert!(others.try_recv().is_err());
        let (url, _requests) = server(answer("200 OK", "", &vec![b'1'; LONGEST_TABLE]));
        assert_eq!(get(&url, false, LONG).unwrap().len(), LONGEST_TABLE);
    }

    #[test]
    fn it_does_not_wait_for_ever() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let start = Instant::now();
        let limit = Duration::from_millis(200);
        assert!(get(&format!("http://{address}/"), false, limit).is_none());
        assert!(start.elapsed() < Duration::from_secs(5));
        drop(listener);
        assert!(get(&format!("http://{address}/"), false, limit).is_none());
    }

    #[test]
    fn nothing_is_sent_without_encryption() {
        let (url, requests) = server(answer("200 OK", "", b"text"));
        assert!(get(&url, true, LONG).is_none());
        assert!(requests.try_recv().is_err());
    }

    #[test]
    fn a_window_without_a_network_gets_nothing() {
        let mut offline = Offline;
        offline.start(Source::CentralBank, Box::new(|| {}));
        assert_eq!(offline.take(), None);
    }

    /// The settings can go from one source to another and back while the first is still slow.
    #[test]
    fn an_answer_to_an_earlier_request_is_thrown_away() {
        let bank = Source::CentralBank;
        let (sender, woken) = channel();
        let wake = || {
            let sender = sender.clone();
            Box::new(move || sender.send(()).unwrap())
        };
        let mut online = Online::new();
        let (finish, wait) = channel::<()>();
        let wait = std::panic::AssertUnwindSafe(wait);
        online.start_with(bank, wake(), move || {
            let wait = wait;
            wait.recv().unwrap();
            None
        });
        online.start_with(bank, wake(), || Some("new".into()));
        woken.recv_timeout(LONG).unwrap();
        assert_eq!(online.take(), Some((bank, Some("new".into()))));
        finish.send(()).unwrap();
        woken.recv_timeout(LONG).unwrap();
        assert_eq!(online.take(), None);
        // The same if both are there already.
        online.start_with(bank, wake(), || None);
        woken.recv_timeout(LONG).unwrap();
        online.start_with(bank, wake(), || Some("newer".into()));
        woken.recv_timeout(LONG).unwrap();
        assert_eq!(online.take(), Some((bank, Some("newer".into()))));
        assert_eq!(online.take(), None);
    }

    /// Goes online, so it only runs by hand.
    #[test]
    #[ignore = "needs the internet"]
    fn real_sources() {
        for source in [Source::CentralBank, Source::Frankfurter] {
            let (sender, woken) = channel();
            let mut online = Online::new();
            online.start(source, Box::new(move || sender.send(()).unwrap()));
            woken.recv_timeout(Duration::from_secs(20)).unwrap();
            let (from, text) = online.take().unwrap();
            assert_eq!(from, source);
            assert!(text.unwrap().contains("USD"));
        }
    }
}
