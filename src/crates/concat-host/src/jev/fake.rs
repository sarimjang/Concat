// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Stand-ins for TypeSafe on loopback ports, for the client's tests. No
//! test reaches the real API.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

/// A reply a stand-in sends.
#[derive(Clone)]
pub(crate) struct Reply {
    status: u16,
    headers: Vec<(String, String)>,
    body: String,
    delay: Duration,
}

impl Reply {
    /// A 200 with `body`.
    pub(crate) fn ok(body: impl Into<String>) -> Reply {
        Reply::status(200, body)
    }

    /// `status` with `body`.
    pub(crate) fn status(status: u16, body: impl Into<String>) -> Reply {
        Reply {
            status,
            headers: Vec::new(),
            body: body.into(),
            delay: Duration::ZERO,
        }
    }

    /// With the header `name: value` as well.
    pub(crate) fn header(mut self, name: &str, value: &str) -> Reply {
        self.headers.push((name.to_owned(), value.to_owned()));
        self
    }

    /// Sent `delay` after the request has been read.
    pub(crate) fn after(mut self, delay: Duration) -> Reply {
        self.delay = delay;
        self
    }

    /// The reply on the wire. Every one closes its connection, so that each
    /// request comes on a connection of its own and they count alike.
    fn bytes(&self) -> Vec<u8> {
        let mut head = format!(
            "HTTP/1.1 {} Reply\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\
             Connection: close\r\n",
            self.status,
            self.body.len()
        );
        for (name, value) in &self.headers {
            head.push_str(&format!("{name}: {value}\r\n"));
        }
        head.push_str("\r\n");
        let mut bytes = head.into_bytes();
        bytes.extend_from_slice(self.body.as_bytes());
        bytes
    }
}

/// A request a stand-in read.
#[derive(Clone, Debug)]
pub(crate) struct Received {
    pub(crate) method: String,
    pub(crate) path: String,
    headers: Vec<(String, String)>,
    pub(crate) body: Vec<u8>,
}

impl Received {
    /// The value of the header `name`, when it was sent.
    pub(crate) fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(sent, _)| sent.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }
}

/// A stand-in serving on a thread of its own until the test ends.
pub(crate) struct Fake {
    /// Where it listens, as an `http` URL.
    pub(crate) url: String,
    received: Arc<Mutex<Vec<Received>>>,
    connections: Arc<AtomicUsize>,
    accepted: Mutex<mpsc::Receiver<()>>,
}

impl Fake {
    /// A stand-in that answers the requests it reads with `replies` in turn,
    /// and with the last of them once they run out.
    pub(crate) fn answering(replies: Vec<Reply>) -> Fake {
        assert!(!replies.is_empty(), "a stand-in needs something to say");
        Fake::start(move |stream, turn| {
            let reply = &replies[turn.min(replies.len() - 1)];
            std::thread::sleep(reply.delay);
            let _ = stream.write_all(&reply.bytes());
            let _ = stream.flush();
            false
        })
    }

    /// A stand-in that reads each request and never answers it, keeping the
    /// connection open.
    pub(crate) fn silent() -> Fake {
        Fake::start(|_, _| true)
    }

    /// Serves each connection with `serve`, which answers its one request
    /// and says whether to keep the connection open.
    fn start(serve: impl Fn(&mut TcpStream, usize) -> bool + Send + 'static) -> Fake {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a loopback port");
        let url = format!("http://{}", listener.local_addr().expect("its address"));
        let received = Arc::new(Mutex::new(Vec::new()));
        let connections = Arc::new(AtomicUsize::new(0));
        let (signal, accepted) = mpsc::channel();
        let (read, counted) = (Arc::clone(&received), Arc::clone(&connections));
        std::thread::spawn(move || {
            let mut kept = Vec::new();
            for (turn, stream) in listener.incoming().enumerate() {
                let Ok(mut stream) = stream else { continue };
                // Counted before anything is answered, so a test that has
                // its answer can count on the count.
                counted.fetch_add(1, Ordering::SeqCst);
                let _ = signal.send(());
                let Some(request) = read_request(&mut stream) else {
                    continue;
                };
                read.lock().expect("the list").push(request);
                if serve(&mut stream, turn) {
                    kept.push(stream);
                }
            }
        });
        Fake {
            url,
            received,
            connections,
            accepted: Mutex::new(accepted),
        }
    }

    /// The requests read so far.
    pub(crate) fn received(&self) -> Vec<Received> {
        self.received.lock().expect("the list").clone()
    }

    /// The connections accepted so far.
    pub(crate) fn connections(&self) -> usize {
        self.connections.load(Ordering::SeqCst)
    }

    /// Waits until the stand-in accepts a connection it has not reported
    /// yet.
    pub(crate) fn wait_for_connection(&self) {
        self.accepted
            .lock()
            .expect("the signal")
            .recv_timeout(Duration::from_secs(10))
            .expect("a connection within 10 seconds");
    }
}

/// A loopback port that is listened on and never served. A connection made
/// to it waits to be accepted whether or not anyone does, so whether one
/// was made can be asked afterwards without a race.
pub(crate) struct Untouched {
    listener: TcpListener,
    /// Where it listens, as an `http` URL.
    pub(crate) url: String,
}

impl Untouched {
    pub(crate) fn new() -> Untouched {
        let listener = TcpListener::bind("127.0.0.1:0").expect("a loopback port");
        listener.set_nonblocking(true).expect("non-blocking");
        let url = format!("http://{}", listener.local_addr().expect("its address"));
        Untouched { listener, url }
    }

    /// Whether anything has connected.
    pub(crate) fn connected(&self) -> bool {
        match self.listener.accept() {
            Ok(_) => true,
            Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => false,
            Err(error) => panic!("the port could not be checked: {error}"),
        }
    }
}

/// A stand-in that answers HTTPS with a certificate nobody trusts: made for
/// these tests, signed by itself, for `localhost`, `127.0.0.1` and `::1`,
/// and valid until 2126. It only shakes hands, and counts who tried.
pub(crate) struct Untrusted {
    /// Where it listens, as an `https` URL.
    pub(crate) url: String,
    connections: Arc<AtomicUsize>,
}

impl Untrusted {
    pub(crate) fn start() -> Untrusted {
        use rustls::pki_types::{CertificateDer, PrivateKeyDer, PrivatePkcs8KeyDer};
        let certificate = CertificateDer::from(&include_bytes!("testdata/untrusted-cert.der")[..]);
        let key = PrivatePkcs8KeyDer::from(&include_bytes!("testdata/untrusted-key.der")[..]);
        let config = rustls::ServerConfig::builder_with_provider(Arc::new(
            rustls::crypto::ring::default_provider(),
        ))
        .with_safe_default_protocol_versions()
        .expect("TLS versions")
        .with_no_client_auth()
        .with_single_cert(vec![certificate], PrivateKeyDer::Pkcs8(key))
        .expect("the test certificate");
        let config = Arc::new(config);
        let listener = TcpListener::bind("127.0.0.1:0").expect("a loopback port");
        let url = format!("https://{}", listener.local_addr().expect("its address"));
        let connections = Arc::new(AtomicUsize::new(0));
        let counted = Arc::clone(&connections);
        std::thread::spawn(move || {
            for stream in listener.incoming() {
                let Ok(mut stream) = stream else { continue };
                counted.fetch_add(1, Ordering::SeqCst);
                let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
                if let Ok(mut tls) = rustls::ServerConnection::new(Arc::clone(&config)) {
                    // Ends when the client refuses the certificate.
                    let _ = tls.complete_io(&mut stream);
                }
            }
        });
        Untrusted { url, connections }
    }

    /// The connections accepted so far.
    pub(crate) fn connections(&self) -> usize {
        self.connections.load(Ordering::SeqCst)
    }
}

/// The request on `stream`: its line, headers and as much body as its
/// `Content-Length` says.
fn read_request(stream: &mut TcpStream) -> Option<Received> {
    stream
        .set_read_timeout(Some(Duration::from_secs(10)))
        .ok()?;
    let mut bytes = Vec::new();
    let mut chunk = [0; 4096];
    let head = loop {
        if let Some(end) = bytes.windows(4).position(|window| window == b"\r\n\r\n") {
            break end + 4;
        }
        let read = stream.read(&mut chunk).ok()?;
        if read == 0 {
            return None;
        }
        bytes.extend_from_slice(&chunk[..read]);
    };
    let text = String::from_utf8_lossy(&bytes[..head]).into_owned();
    let mut lines = text.split("\r\n");
    let mut first = lines.next()?.split(' ');
    let (method, path) = (first.next()?.to_owned(), first.next()?.to_owned());
    let headers: Vec<(String, String)> = lines
        .filter_map(|line| line.split_once(':'))
        .map(|(name, value)| (name.trim().to_owned(), value.trim().to_owned()))
        .collect();
    let length = headers
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
        .and_then(|(_, value)| value.parse::<usize>().ok())
        .unwrap_or(0);
    let mut body = bytes[head..].to_vec();
    while body.len() < length {
        let read = stream.read(&mut chunk).ok()?;
        if read == 0 {
            break;
        }
        body.extend_from_slice(&chunk[..read]);
    }
    Some(Received {
        method,
        path,
        headers,
        body,
    })
}
