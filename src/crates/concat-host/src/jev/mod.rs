// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Concat's one connection to Jev, TypeSafe's classification model, which
//! answers a question about some state with probabilities rather than
//! text.
//!
//! A feature that asks Jev builds one [`JevClient`] with the key the user
//! saved ([`crate::secrets::load_jev_key`]) or, headless, the one in the
//! environment ([`crate::secrets::jev_key_from_env`]), shares it in an
//! `Arc`, and calls [`JevClient::ask`] on a thread of its own. Whatever
//! [`Unavailable`] it gets back, it does what it did before Jev.
//!
//! What the client keeps to:
//!
//! - Without a key nothing is sent and nothing is written.
//! - Calls go only to TypeSafe, trusting only the root certificates Concat
//!   ships and following no redirect.
//! - Before a question is sent, this month's spend is checked against a
//!   budget, from a usage file that records tokens and never what was
//!   asked.
//! - A few calls at most are in flight, and a rate limit is waited out
//!   only within a deadline.
//! - The key is in no log, no reason and no file but `secrets.json`.

use std::fmt;
use std::io::Read;
use std::net::IpAddr;
use std::sync::{Condvar, Mutex, PoisonError};
use std::time::{Duration, Instant, SystemTime};

use crate::dirs::AppDirs;
use crate::secrets::Secret;
use ledger::Ledger;

mod band;
pub mod desktop;
#[cfg(test)]
mod desktop_generation_tests;
#[cfg(test)]
pub(crate) mod fake;
mod ledger;
pub mod search;
mod status;
mod usage;
pub use usage::{UsageSnapshot, read_usage};
mod wire;

pub use band::{BandThresholds, JevBand, JevJudgement, RuleVerdict};
pub use desktop::{DesktopControl, DesktopError, DesktopPolicy};
pub use status::{Disabled, JevState, JevStatus, KeySource, desktop_status, status};
pub use wire::{Answer, JevReply, JevRequest, NoulCriteria, Question};

/// Where calls go, unless a test points a client at a stand-in.
const ENDPOINT: &str = "https://api.typesafe.ai";

/// The most of a response's body that is read: far more than any answer
/// holds, and a bound on what a server can make Concat keep.
const BODY_LIMIT: u64 = 8 << 20;

/// How many times a call is tried, at most.
const ATTEMPTS: usize = 3;

/// How long to wait before the second try and the third, when the server
/// does not say.
const WAITS: [Duration; ATTEMPTS - 1] = [Duration::from_millis(500), Duration::from_secs(1)];

/// The longest wait a `Retry-After` is taken at.
const LONGEST_WAIT: Duration = Duration::from_secs(10);

/// How much of a refusal's body is read for its detail.
const DETAIL_READ: u64 = 64 << 10;

/// How much of it the detail keeps, in characters.
const DETAIL_LIMIT: usize = 300;

/// How much of a name the server gives, such as a model's, is kept, in
/// characters: far more than any model name, and a bound on what one can
/// add to a line of the usage file.
const NAME_LIMIT: usize = 100;

/// Concat's client for Jev: one for the app, shared in an `Arc`.
///
/// Its calls block. [`ask`](JevClient::ask) and [`check`](JevClient::check)
/// return within about the deadline plus one read timeout, 30 seconds with
/// the defaults: no try is begun after the deadline, and each is bounded by
/// the read timeout. Looking up TypeSafe's address is bounded only by the
/// system's resolver. So never call them on the UI's sync path or the Api's
/// hub thread, where a wait that long freezes the window or every client of
/// the Api; call them on a thread of the feature's own.
pub struct JevClient {
    key: Option<Secret>,
    config: JevConfig,
    endpoint: String,
    agent: ureq::Agent,
    ledger: Ledger,
    slots: Slots,
    desktop: Option<desktop::DesktopCapture>,
    #[cfg(test)]
    desktop_hook: Option<std::sync::Arc<dyn Fn(DesktopHookPoint) + Send + Sync>>,
    #[cfg(test)]
    http_observer: Option<std::sync::Arc<std::sync::atomic::AtomicUsize>>,
}

#[cfg(test)]
#[derive(Clone, Copy, PartialEq, Eq)]
enum DesktopHookPoint {
    BeforeSlot,
    BeforeAttempt,
    AfterAdmission,
    BeforeRetry,
    AfterResponse,
}

#[cfg(test)]
static HTTP_OBSERVERS: std::sync::OnceLock<
    Mutex<
        std::collections::HashMap<
            std::path::PathBuf,
            std::sync::Weak<std::sync::atomic::AtomicUsize>,
        >,
    >,
> = std::sync::OnceLock::new();

/// Test-only observation keyed to an isolated data directory, including clients
/// constructed on background threads. Expired observers cannot affect peers.
#[cfg(test)]
fn observe_http(dirs: &AppDirs) -> std::sync::Arc<std::sync::atomic::AtomicUsize> {
    let count = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
    HTTP_OBSERVERS
        .get_or_init(Default::default)
        .lock()
        .unwrap()
        .insert(dirs.data.clone(), std::sync::Arc::downgrade(&count));
    count
}

/// A client is shared between threads: features call it from their own.
const _: () = {
    const fn shared<T: Send + Sync>() {}
    shared::<JevClient>()
};

impl JevClient {
    /// A client that calls Jev with `key`, as `config` says, and keeps its
    /// usage in `dirs`' data folder. Without a key it answers every call
    /// with [`Unavailable::NoKey`]. Nothing is read or connected to until a
    /// call is made.
    ///
    /// Its one agent trusts only the root certificates Concat ships
    /// (`net::strict_agent_without_redirects`): on a network that inspects
    /// HTTPS, Jev is unavailable rather than seen by the network. It follows
    /// no redirect, so a call reaches the endpoint or nothing.
    pub fn new(key: Option<Secret>, config: JevConfig, dirs: &AppDirs) -> JevClient {
        JevClient {
            agent: crate::net::strict_agent_without_redirects(
                config.connect_timeout,
                config.read_timeout,
            ),
            ledger: Ledger::new(dirs),
            slots: Slots::new(config.max_in_flight),
            endpoint: ENDPOINT.to_owned(),
            key,
            config,
            desktop: None,
            #[cfg(test)]
            desktop_hook: None,
            #[cfg(test)]
            http_observer: HTTP_OBSERVERS.get().and_then(|observers| {
                observers
                    .lock()
                    .unwrap()
                    .get(&dirs.data)
                    .and_then(std::sync::Weak::upgrade)
            }),
        }
    }

    /// Bind only the ticket captured before loading this client's credential.
    /// An already-bound client cannot be rebound to refresh an old credential.
    pub fn with_desktop(mut self, capture: desktop::DesktopCapture) -> Self {
        if self.desktop.is_none() {
            self.config.monthly_budget_usd = capture.policy().monthly_budget_usd;
            self.desktop = Some(capture);
        }
        self
    }

    /// Borrow the worker's reservation; retain ownership through publication.
    pub fn ask_with_work(
        &self,
        request: &JevRequest,
        work: &desktop::DesktopWork,
    ) -> Result<JevReply, Unavailable> {
        let capture = self.desktop.as_ref().ok_or(Unavailable::Busy)?;
        capture.authorize(work, desktop::Purpose::Search)?;
        let result = self.ask_inner(request);
        // Billing happens in ask_inner before obsolete success is discarded.
        // Consumers still recheck at their own publication boundary.
        capture.ensure_search_current()?;
        result
    }

    /// The reservation supplies explicit-action authority, including while off.
    pub fn check_with_work(&self, work: &desktop::DesktopWork) -> Result<Vec<String>, Unavailable> {
        let capture = self.desktop.as_ref().ok_or(Unavailable::Busy)?;
        capture.authorize(work, desktop::Purpose::Check)?;
        let result = self.check_inner();
        capture.ensure_current()?;
        result
    }

    #[cfg(test)]
    fn hook(&self, point: DesktopHookPoint) {
        if let Some(hook) = &self.desktop_hook {
            hook(point);
        }
    }

    /// The client calling `url` in place of TypeSafe: for a test's
    /// stand-in, so only an `http` or `https` address on this machine's
    /// loopback is taken - `localhost`, `::1`, or one in `127.0.0.0/8`.
    /// Anything else would send the key wherever it named.
    pub fn with_endpoint(self, url: &str) -> Result<JevClient, EndpointRefused> {
        if !loopback(&self.agent, url) {
            return Err(EndpointRefused {
                url: url.to_owned(),
            });
        }
        Ok(JevClient {
            endpoint: url.trim_end_matches('/').to_owned(),
            ..self
        })
    }

    /// Asks Jev `request`, and blocks until it answers or cannot: never on
    /// the UI's sync path or the Api's hub thread (see [`JevClient`]).
    ///
    /// Refused before anything is sent without a key, when no place among
    /// the calls in flight comes free in time, when this month's spend has
    /// reached the budget or cannot be read, and when this month's usage
    /// file cannot be opened to add the call's line. An answered call adds
    /// its line to that file.
    pub fn ask(&self, request: &JevRequest) -> Result<JevReply, Unavailable> {
        if let Some(capture) = &self.desktop {
            return Err(capture.refusal());
        }
        self.ask_inner(request)
    }

    fn ask_inner(&self, request: &JevRequest) -> Result<JevReply, Unavailable> {
        let began = Instant::now();
        let key = self.key.as_ref().ok_or(Unavailable::NoKey)?;
        // A place first, so that the budget is checked against what the
        // calls before this one spent, not what they had spent when it began
        // to wait.
        let _slot = self.slot()?;
        self.within_budget()?;
        let mut usage = self.open_usage()?;
        let body = wire::body(&self.config.model, request);
        let response = self.call(began, key, "POST", "/v1/systemone", Some(&body))?;
        let bytes = read_body(response)?;
        if let Some((model, tokens)) = wire::billed(&bytes) {
            // Written the way the usage file writes it, and only then with
            // the key hidden: hidden last, so that nothing done to the name
            // after can spell the key again. The file writing it once more
            // changes nothing.
            let model = scrubbed(
                &ledger::field(model.as_deref().unwrap_or(&self.config.model)),
                key,
                NAME_LIMIT,
            );
            // Visible ASCII only, so it can neither end the line nor forge
            // one, and is logged as it is: escaping it would change it after
            // the key was hidden.
            log::debug!("jev: {tokens} input tokens, model {model}");
            self.record(&mut usage, &model, tokens);
        }
        let mut reply = wire::reply(&bytes, request)?;
        reply.model = scrubbed(&reply.model, key, NAME_LIMIT);
        reply.seconds = began.elapsed().as_secs_f64();
        log::debug!("jev: answered in {} ms", began.elapsed().as_millis());
        Ok(reply)
    }

    /// Checks that TypeSafe can be reached and takes the key, by listing the
    /// models it offers. A check is not held to the budget and adds nothing
    /// to the usage file: its response reports no usage. It blocks like
    /// [`ask`](JevClient::ask), and shares its places in flight.
    pub fn check(&self) -> Result<Vec<String>, Unavailable> {
        if let Some(capture) = &self.desktop {
            return Err(capture.refusal());
        }
        self.check_inner()
    }

    fn check_inner(&self) -> Result<Vec<String>, Unavailable> {
        let began = Instant::now();
        let key = self.key.as_ref().ok_or(Unavailable::NoKey)?;
        let _slot = self.slot()?;
        let response = self.call(began, key, "GET", "/v1/models", None)?;
        let bytes = read_body(response)?;
        let names = wire::models(&bytes).ok_or(Unavailable::Malformed)?;
        Ok(names
            .iter()
            .map(|name| scrubbed(name, key, NAME_LIMIT))
            .collect())
    }

    /// This month's spend as the usage file has it, without a connection;
    /// [`Unavailable::BudgetUnknown`] when the file is there but cannot be
    /// read.
    pub fn spend(&self) -> Result<Spend, Unavailable> {
        month_spend(&self.ledger, self.config.monthly_budget_usd)
    }

    /// A place among the calls in flight, waiting for one as long as the
    /// configuration says; [`Unavailable::Busy`] when none comes free.
    fn slot(&self) -> Result<Slot<'_>, Unavailable> {
        #[cfg(test)]
        self.hook(DesktopHookPoint::BeforeSlot);
        self.slots.take(self.config.queue_wait).ok_or_else(|| {
            log::debug!("jev: not sent: busy");
            Unavailable::Busy
        })
    }

    /// Refuses a call before anything is sent when this month's spend has
    /// reached the budget, or cannot be known.
    fn within_budget(&self) -> Result<(), Unavailable> {
        let spend = self.spend()?;
        if exhausted(&spend, self.config.monthly_budget_usd) {
            log::debug!("jev: not sent: budget_exceeded");
            return Err(Unavailable::BudgetExceeded {
                spent_usd: spend.usd,
                budget_usd: spend.budget_usd,
            });
        }
        Ok(())
    }

    /// This month's usage file, open to add the call's line, before the
    /// call is sent; [`Unavailable::BudgetUnknown`] when it cannot be
    /// opened, since a call that cannot be recorded leaves the budget
    /// unable to refuse the next one.
    fn open_usage(&self) -> Result<ledger::Usage, Unavailable> {
        let now = SystemTime::now();
        self.ledger.open(now).map_err(|error| {
            log::warn!(
                "jev: {} cannot be written, so the budget cannot be kept: {error}",
                self.ledger.file(now).display()
            );
            log::debug!("jev: not sent: budget_unknown");
            Unavailable::BudgetUnknown
        })
    }

    /// Adds a call's line to the usage file opened before it was sent. A
    /// line that cannot be written now is logged and the answer still
    /// returned: the call is paid for, and losing its record is better
    /// than losing it.
    fn record(&self, usage: &mut ledger::Usage, model: &str, tokens: u64) {
        if let Err(error) = usage.add(SystemTime::now(), model, tokens) {
            log::warn!(
                "jev: a call's usage could not be added to {}: {error}",
                usage.path().display()
            );
        }
    }

    /// Sends `method` to `path` with the key, and with `json` as the body
    /// when there is one, for a call that `began`. A 429 or a 529 is tried
    /// again, up to three tries in all,
    /// after the wait its `Retry-After` asks for or half a second and then
    /// a second, as long as the wait ends before the deadline. Nothing else
    /// is tried again: no other status gets better by asking twice, and a
    /// network that is down would only make the caller wait longer for the
    /// answer it falls back to anyway.
    fn call(
        &self,
        began: Instant,
        key: &Secret,
        method: &str,
        path: &str,
        json: Option<&[u8]>,
    ) -> Result<ureq::Response, Unavailable> {
        let url = format!("{}{path}", self.endpoint);
        let bearer = format!("Bearer {}", key.expose());
        let mut attempt = 0;
        loop {
            attempt += 1;
            #[cfg(test)]
            self.hook(DesktopHookPoint::BeforeAttempt);
            let _admission = if let Some(capture) = &self.desktop {
                let purpose = if method == "GET" {
                    desktop::Purpose::Check
                } else {
                    desktop::Purpose::Search
                };
                Some(capture.admit(purpose)?)
            } else {
                None
            };
            #[cfg(test)]
            self.hook(DesktopHookPoint::AfterAdmission);
            #[cfg(test)]
            if let Some(count) = &self.http_observer {
                count.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            }
            let tried = Instant::now();
            let request = self
                .agent
                .request(method, &url)
                .timeout(self.attempt_limit(began))
                .set("Authorization", &bearer);
            let sent = match json {
                Some(body) => request
                    .set("Content-Type", "application/json")
                    .send_bytes(body),
                None => request.call(),
            };
            let (busy, response) = match sent {
                Ok(response) => {
                    #[cfg(test)]
                    self.hook(DesktopHookPoint::AfterResponse);
                    log::debug!(
                        "jev: {method} {path}, try {attempt}: {} in {} ms",
                        response.status(),
                        tried.elapsed().as_millis()
                    );
                    // A redirect is not followed, and what it says is not an
                    // answer: its body is left unread.
                    if (300..400).contains(&response.status()) {
                        return Err(Unavailable::Malformed);
                    }
                    refused_keys(|refused| refused.retain(|print| *print != fingerprint(key)));
                    return Ok(response);
                }
                Err(ureq::Error::Status(status, response)) => {
                    log::debug!(
                        "jev: {method} {path}, try {attempt}: {status} in {} ms",
                        tried.elapsed().as_millis()
                    );
                    match status {
                        429 => (Unavailable::RateLimited, response),
                        529 => (Unavailable::Overloaded, response),
                        _ => {
                            if status == 401 {
                                log::warn!("{KEY_REFUSED_LOG}");
                                refused_keys(|refused| {
                                    if !refused.contains(&fingerprint(key)) {
                                        refused.push(fingerprint(key));
                                    }
                                });
                            }
                            return Err(refusal(status, response, key));
                        }
                    }
                }
                Err(ureq::Error::Transport(transport)) => {
                    let reason =
                        transport_reason(transport.kind(), std::error::Error::source(&transport));
                    log::debug!(
                        "jev: {method} {path}, try {attempt}: {} ({:?}) in {} ms",
                        reason.reason(),
                        transport.kind(),
                        tried.elapsed().as_millis()
                    );
                    return Err(reason);
                }
            };
            if attempt == ATTEMPTS {
                return Err(busy);
            }
            let wait = retry_after(&response).unwrap_or(WAITS[attempt - 1]);
            if began.elapsed().saturating_add(wait) > self.config.deadline {
                return Err(busy);
            }
            #[cfg(test)]
            self.hook(DesktopHookPoint::BeforeRetry);
            std::thread::sleep(wait);
        }
    }

    /// The longest one try may take, from its start to the last byte of the
    /// response: the read timeout, and never so long that the call it
    /// belongs to, which `began`, ends more than a read timeout after its
    /// deadline.
    ///
    /// ureq bounds a request either read by read or as a whole: once a
    /// request has a timeout of its own, the agent's read timeout no longer
    /// applies to it. The whole is what stops a server that sends a byte at
    /// a time from holding a call open. It runs from before the connection
    /// is made, so connecting and the TLS handshake take their time from
    /// it; connecting itself is also bounded by the connect timeout, which
    /// ureq keeps either way.
    fn attempt_limit(&self, began: Instant) -> Duration {
        let left = self
            .config
            .deadline
            .saturating_add(self.config.read_timeout)
            .saturating_sub(began.elapsed());
        self.config
            .read_timeout
            .min(left)
            .max(Duration::from_millis(1))
    }
}

/// The places for calls in flight, shared by questions and checks.
struct Slots {
    taken: Mutex<usize>,
    freed: Condvar,
    limit: usize,
    #[cfg(test)]
    wait_observed: Option<std::sync::mpsc::Sender<()>>,
}

impl Slots {
    /// `limit` places; none would stop every call, so 0 is taken as 1.
    fn new(limit: usize) -> Slots {
        Slots {
            taken: Mutex::new(0),
            freed: Condvar::new(),
            limit: limit.max(1),
            #[cfg(test)]
            wait_observed: None,
        }
    }

    /// A place, once one is free within `wait`.
    fn take(&self, wait: Duration) -> Option<Slot<'_>> {
        // The count is only ever a number changed in one step, so a thread
        // that panicked while holding it left it whole.
        let taken = self.taken.lock().unwrap_or_else(PoisonError::into_inner);
        let (mut taken, _) = self
            .freed
            .wait_timeout_while(taken, wait, |taken| {
                #[cfg(test)]
                if *taken >= self.limit {
                    if let Some(observed) = &self.wait_observed {
                        let _ = observed.send(());
                    }
                }
                *taken >= self.limit
            })
            .unwrap_or_else(PoisonError::into_inner);
        if *taken >= self.limit {
            return None;
        }
        *taken += 1;
        Some(Slot(self))
    }
}

/// A place taken, given back when dropped, however the call ends.
struct Slot<'a>(&'a Slots);

impl Drop for Slot<'_> {
    fn drop(&mut self) {
        let mut taken = self.0.taken.lock().unwrap_or_else(PoisonError::into_inner);
        *taken -= 1;
        drop(taken);
        self.0.freed.notify_one();
    }
}

/// This month's spend on Jev, as the usage file records it.
#[cfg_attr(feature = "schema", derive(schemars::JsonSchema))]
#[derive(Clone, Debug, PartialEq, serde::Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Spend {
    /// The UTC month, as `YYYY-MM`.
    pub month: String,
    /// The input tokens recorded this month.
    pub input_tokens: u64,
    /// What they cost in US dollars at TypeSafe's price when this was
    /// written: an estimate, since a price can change.
    pub usd: f64,
    /// The monthly budget in US dollars.
    pub budget_usd: f64,
}

/// `nano` billionths of a US dollar, in dollars.
fn usd(nano: u64) -> f64 {
    nano as f64 / 1e9
}

/// This month's spend as `ledger` has it, against `budget_usd`, without a
/// connection; [`Unavailable::BudgetUnknown`] when the file is there but
/// cannot be read.
fn month_spend(ledger: &Ledger, budget_usd: f64) -> Result<Spend, Unavailable> {
    month_spend_at(ledger, budget_usd, SystemTime::now())
}

fn month_spend_at(ledger: &Ledger, budget_usd: f64, now: SystemTime) -> Result<Spend, Unavailable> {
    let input_tokens = ledger.tokens(now).map_err(|error| {
        log::warn!(
            "jev: {} could not be read, so the budget cannot be checked: {error}",
            ledger.file(now).display()
        );
        Unavailable::BudgetUnknown
    })?;
    Ok(Spend {
        month: ledger::month(now),
        input_tokens,
        usd: usd(ledger::nano_usd(input_tokens)),
        budget_usd: usd(ledger::budget_nano_usd(budget_usd)),
    })
}

/// Whether `spend` has reached `budget_usd`, so nothing more is sent this
/// month. Compared in billionths of a dollar, as recorded, not in the
/// rounded dollars [`Spend`] reports.
fn exhausted(spend: &Spend, budget_usd: f64) -> bool {
    ledger::nano_usd(spend.input_tokens) >= ledger::budget_nano_usd(budget_usd)
}

/// An endpoint a client would not take: not on this machine's loopback.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct EndpointRefused {
    /// The endpoint refused.
    pub url: String,
}

impl fmt::Display for EndpointRefused {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{} is not a loopback address, and only a loopback address may stand in for TypeSafe",
            self.url
        )
    }
}

impl std::error::Error for EndpointRefused {}

/// Whether `url` is an `http` or `https` address on this machine's loopback
/// with no query or fragment. The host is the one a URL parser reads, so
/// `127.0.0.1.example.com` is a name like any other.
fn loopback(agent: &ureq::Agent, url: &str) -> bool {
    let Ok(parsed) = agent.get(url).request_url() else {
        return false;
    };
    let address = parsed.as_url();
    if !matches!(parsed.scheme(), "http" | "https")
        || address.query().is_some()
        || address.fragment().is_some()
    {
        return false;
    }
    let host = parsed.host();
    host == "localhost"
        || host
            .trim_start_matches('[')
            .trim_end_matches(']')
            .parse::<IpAddr>()
            .is_ok_and(|ip| ip.is_loopback())
}

/// The warning a refused key leaves in the log: it names no key.
pub(crate) const KEY_REFUSED_LOG: &str = "jev: TypeSafe refused the API key; jev_status reports key_rejected until a request with it works";

/// The keys TypeSafe refused in this process and has not accepted since,
/// by [`fingerprint`]: in memory only, so a restart forgets them.
static REFUSED_KEYS: std::sync::Mutex<Vec<u64>> = std::sync::Mutex::new(Vec::new());

fn refused_keys<T>(with: impl FnOnce(&mut Vec<u64>) -> T) -> T {
    with(
        &mut REFUSED_KEYS
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner()),
    )
}

/// A key's stand-in for [`REFUSED_KEYS`]: a hash, so the key itself is
/// kept nowhere new.
fn fingerprint(key: &Secret) -> u64 {
    use std::hash::{Hash, Hasher};
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    key.expose().hash(&mut hasher);
    hasher.finish()
}

/// Whether TypeSafe refused `key` in this process and has not accepted it
/// since (`jev.status` reports `key_rejected`).
pub(crate) fn refused(key: &Secret) -> bool {
    refused_keys(|refused| refused.contains(&fingerprint(key)))
}

/// What a status other than 429 and 529 means.
fn refusal(status: u16, response: ureq::Response, key: &Secret) -> Unavailable {
    match status {
        401 => Unavailable::Unauthorized,
        400..=499 => Unavailable::Rejected {
            status,
            detail: detail(response, key),
        },
        500..=599 => Unavailable::ServerError { status },
        _ => Unavailable::Malformed,
    }
}

/// The start of a refusal's body, so that a developer can see which field
/// was wrong: [`scrubbed`] to at most [`DETAIL_LIMIT`] characters.
fn detail(response: ureq::Response, key: &Secret) -> String {
    let mut bytes = Vec::new();
    // What arrived before a timeout or a reset is still worth showing.
    let _ = response
        .into_reader()
        .take(DETAIL_READ)
        .read_to_end(&mut bytes);
    scrubbed(&String::from_utf8_lossy(&bytes), key, DETAIL_LIMIT)
}

/// `text` from the server, fit to leave the client: the key replaced by
/// `***` wherever the server repeated it, then cut to at most `limit`
/// characters. Replaced before it is cut, so no part of a key is left where
/// the cut falls. Should the key still show - a `***` can join what is
/// beside it into a key with `*` in it - nothing is kept but `***`.
fn scrubbed(text: &str, key: &Secret, limit: usize) -> String {
    let scrubbed: String = text
        .replace(key.expose(), "***")
        .chars()
        .take(limit)
        .collect();
    if scrubbed.contains(key.expose()) {
        "***".to_owned()
    } else {
        scrubbed
    }
}

/// The wait a response's `Retry-After` asks for, when it is a whole number
/// of seconds, and at most [`LONGEST_WAIT`].
fn retry_after(response: &ureq::Response) -> Option<Duration> {
    let seconds: u64 = response.header("Retry-After")?.trim().parse().ok()?;
    Some(Duration::from_secs(seconds).min(LONGEST_WAIT))
}

/// What a failure to get a response at all means, from the kind of failure
/// and what caused it.
fn transport_reason(
    kind: ureq::ErrorKind,
    source: Option<&(dyn std::error::Error + 'static)>,
) -> Unavailable {
    let causes = causes(source);
    let read_timed_out = || {
        causes.iter().any(|cause| {
            cause
                .downcast_ref::<std::io::Error>()
                .is_some_and(timed_out)
        })
    };
    // ureq reports a failed TLS handshake as a connection that failed; only
    // what caused it tells a certificate it does not trust from a network
    // that is down.
    let untrusted = || {
        causes.iter().any(|cause| {
            matches!(
                cause.downcast_ref::<rustls::Error>(),
                Some(rustls::Error::InvalidCertificate(_))
            )
        })
    };
    match kind {
        ureq::ErrorKind::ConnectionFailed if untrusted() => Unavailable::UntrustedCertificate,
        ureq::ErrorKind::Io if read_timed_out() => Unavailable::Timeout,
        ureq::ErrorKind::BadStatus | ureq::ErrorKind::BadHeader => Unavailable::Malformed,
        _ => Unavailable::Offline,
    }
}

/// `first` and what caused it, in turn. An `io::Error` is looked inside for
/// the error it carries, which its own `source` skips over.
fn causes<'a>(
    first: Option<&'a (dyn std::error::Error + 'static)>,
) -> Vec<&'a (dyn std::error::Error + 'static)> {
    let mut causes = Vec::new();
    let mut next = first;
    while let Some(cause) = next {
        causes.push(cause);
        next = match cause.downcast_ref::<std::io::Error>() {
            Some(io) => io
                .get_ref()
                .map(|inner| inner as &(dyn std::error::Error + 'static)),
            None => cause.source(),
        };
        // A chain that came back on itself would never end.
        if causes.len() == 16 {
            break;
        }
    }
    causes
}

/// The body of `response`, up to [`BODY_LIMIT`].
fn read_body(response: ureq::Response) -> Result<Vec<u8>, Unavailable> {
    let mut bytes = Vec::new();
    match response
        .into_reader()
        .take(BODY_LIMIT)
        .read_to_end(&mut bytes)
    {
        Ok(_) => Ok(bytes),
        Err(error) if timed_out(&error) => Err(Unavailable::Timeout),
        Err(_) => Err(Unavailable::Offline),
    }
}

/// Whether `error` is a read that ran out of time. A socket's read timeout
/// shows as `WouldBlock` on some systems and `TimedOut` on others.
fn timed_out(error: &std::io::Error) -> bool {
    matches!(
        error.kind(),
        std::io::ErrorKind::TimedOut | std::io::ErrorKind::WouldBlock
    )
}

/// How a client calls Jev.
#[derive(Clone, Debug, PartialEq)]
pub struct JevConfig {
    /// The model asked, by version: `jev-1.14.0`. An alias such as
    /// `jev-latest` would change the answers, and every threshold tuned on
    /// them, whenever TypeSafe moved it.
    pub model: String,
    /// The most this month's calls may cost, in US dollars: 1. Not a
    /// number, or below zero, counts as zero, which sends nothing.
    pub monthly_budget_usd: f64,
    /// How long a connection may take to open: 5 seconds.
    pub connect_timeout: Duration,
    /// How long a response may take to arrive: 10 seconds.
    pub read_timeout: Duration,
    /// How long after a call begins it may still wait to try again: 20
    /// seconds.
    pub deadline: Duration,
    /// How many calls may be in flight together: 4. Zero counts as one.
    pub max_in_flight: usize,
    /// How long a call waits for a place among them before it is refused
    /// as busy: 10 seconds.
    pub queue_wait: Duration,
}

impl Default for JevConfig {
    fn default() -> JevConfig {
        JevConfig {
            model: "jev-1.14.0".to_owned(),
            monthly_budget_usd: 1.0,
            connect_timeout: Duration::from_secs(5),
            read_timeout: Duration::from_secs(10),
            deadline: Duration::from_secs(20),
            max_in_flight: 4,
            queue_wait: Duration::from_secs(10),
        }
    }
}

/// Why Jev did not answer. A feature that embeds Jev does what it did
/// before Jev whenever it gets one of these, and can tell which by its
/// [`reason`](Unavailable::reason).
#[derive(Clone, Debug, PartialEq)]
pub enum Unavailable {
    /// Desktop policy is disabled, failure-latched, or being changed.
    UserDisabled,
    /// The client was made without a key. Nothing was sent.
    NoKey,
    /// This month's spend has reached the budget. Nothing was sent.
    BudgetExceeded {
        /// This month's spend in US dollars, as the usage file prices it.
        spent_usd: f64,
        /// The monthly budget in US dollars.
        budget_usd: f64,
    },
    /// This month's usage file is there but could not be read, so the
    /// budget could not be checked. Nothing was sent.
    BudgetUnknown,
    /// As many calls as the client allows were in flight for as long as a
    /// call may wait. Nothing was sent.
    Busy,
    /// No connection could be made: no network, no address for the name,
    /// nothing listening.
    Offline,
    /// The server's certificate does not chain to a root Concat ships, as
    /// on a network that inspects HTTPS. Not tried again.
    UntrustedCertificate,
    /// The response did not arrive in time.
    Timeout,
    /// TypeSafe refused the key: 401.
    Unauthorized,
    /// TypeSafe's rate limit held through every try: 429.
    RateLimited,
    /// TypeSafe was overloaded through every try: 529.
    Overloaded,
    /// TypeSafe refused the request: a 4xx other than 401 and 429.
    Rejected {
        /// The HTTP status.
        status: u16,
        /// The start of the response's body, at most 300 characters, with
        /// the key replaced by `***` wherever it appeared.
        detail: String,
    },
    /// TypeSafe failed: a 5xx other than 529.
    ServerError {
        /// The HTTP status.
        status: u16,
    },
    /// The response could not be read as an answer to the questions asked.
    Malformed,
}

impl Unavailable {
    /// The reason as a code that stays the same from release to release,
    /// for a feature or a tool to act on: `no_key`, `budget_exceeded`,
    /// `budget_unknown`, `busy`, `offline`, `untrusted_certificate`,
    /// `timeout`, `unauthorized`, `rate_limited`, `overloaded`, `rejected`,
    /// `server_error`, `malformed` or desktop-only `user_disabled`.
    pub fn reason(&self) -> &'static str {
        match self {
            Unavailable::UserDisabled => "user_disabled",
            Unavailable::NoKey => "no_key",
            Unavailable::BudgetExceeded { .. } => "budget_exceeded",
            Unavailable::BudgetUnknown => "budget_unknown",
            Unavailable::Busy => "busy",
            Unavailable::Offline => "offline",
            Unavailable::UntrustedCertificate => "untrusted_certificate",
            Unavailable::Timeout => "timeout",
            Unavailable::Unauthorized => "unauthorized",
            Unavailable::RateLimited => "rate_limited",
            Unavailable::Overloaded => "overloaded",
            Unavailable::Rejected { .. } => "rejected",
            Unavailable::ServerError { .. } => "server_error",
            Unavailable::Malformed => "malformed",
        }
    }
}

impl fmt::Display for Unavailable {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Unavailable::UserDisabled => f.write_str("desktop Jev use is disabled"),
            Unavailable::NoKey => f.write_str("no Jev API key is set"),
            Unavailable::BudgetExceeded {
                spent_usd,
                budget_usd,
            } => write!(
                f,
                "this month's Jev spend, about US${spent_usd}, has reached its budget of US${budget_usd}"
            ),
            Unavailable::BudgetUnknown => f.write_str(
                "this month's Jev usage file could not be read, so the budget could not be checked",
            ),
            Unavailable::Busy => f.write_str("too many Jev calls were already in flight"),
            Unavailable::Offline => f.write_str("TypeSafe could not be reached"),
            Unavailable::UntrustedCertificate => f.write_str(
                "the connection to TypeSafe was not trusted: its certificate does not chain to a \
                 root Concat ships, as happens on a network that inspects HTTPS",
            ),
            Unavailable::Timeout => f.write_str("TypeSafe did not answer in time"),
            Unavailable::Unauthorized => f.write_str("TypeSafe refused the API key"),
            Unavailable::RateLimited => f.write_str("TypeSafe's rate limit was reached"),
            Unavailable::Overloaded => f.write_str("TypeSafe was overloaded"),
            Unavailable::Rejected { status, detail } => {
                write!(f, "TypeSafe refused the request ({status}): {detail}")
            }
            Unavailable::ServerError { status } => write!(f, "TypeSafe failed ({status})"),
            Unavailable::Malformed => f.write_str("TypeSafe's answer could not be read"),
        }
    }
}

impl std::error::Error for Unavailable {}

#[cfg(test)]
mod tests {
    use super::fake::{Fake, Reply, Untouched, Untrusted};
    use super::wire::tests::{SEARCH_BODY, search};
    use super::*;

    /// The key every test client carries.
    const KEY: &str = "ts_abc123";

    /// A scratch app folder, gone when the first value is dropped.
    fn scratch() -> (tempfile::TempDir, AppDirs) {
        let folder = tempfile::tempdir().expect("a scratch folder");
        let dirs = AppDirs::under(folder.path());
        (folder, dirs)
    }

    /// A client with [`KEY`] that calls the stand-in at `url`.
    fn client(url: &str, config: JevConfig, dirs: &AppDirs) -> JevClient {
        JevClient::new(Some(Secret::new(KEY).expect("a key")), config, dirs)
            .with_endpoint(url)
            .expect("a loopback endpoint")
    }

    /// Jev's answer to [`search`], from `model` for `tokens` input tokens.
    fn answer(model: &str, tokens: u64) -> String {
        serde_json::json!({
            "model": model,
            "answers": {
                "best": {
                    "type": "choice",
                    "choice": "blur",
                    "confidence": 0.8,
                    "probabilities": {"zoom": 0.05, "blur": 0.9, "fade": 0.05}
                },
                "exists": {"type": "noul", "noul": 0.97}
            },
            "usage": {"input_tokens": tokens, "output_tokens": 0}
        })
        .to_string()
    }

    #[test]
    fn only_loopback_endpoints_replace_the_default() {
        let (_folder, dirs) = scratch();
        let made = || JevClient::new(None, JevConfig::default(), &dirs);
        assert_eq!(made().endpoint, "https://api.typesafe.ai");
        for (url, taken) in [
            ("http://127.0.0.1:8123", true),
            ("http://localhost:8123", true),
            ("https://[::1]:8123", true),
            ("http://127.45.6.7:8123", true),
            ("https://example.com", false),
            ("http://10.0.0.5:8123", false),
            ("http://127.0.0.1.example.com", false),
            ("http://[::ffff:127.0.0.1]:8123", false),
            ("ftp://127.0.0.1:8123", false),
            ("http://127.0.0.1:8123/?next=https://example.com", false),
            ("127.0.0.1:8123", false),
        ] {
            assert_eq!(made().with_endpoint(url).is_ok(), taken, "{url}");
        }
        // A trailing slash is dropped, so that a path joins on cleanly.
        let slashed = made().with_endpoint("http://127.0.0.1:8123/");
        assert_eq!(
            slashed.map(|client| client.endpoint).as_deref(),
            Ok("http://127.0.0.1:8123")
        );
    }

    #[test]
    fn a_keyless_client_stays_off_the_network() {
        let (_folder, dirs) = scratch();
        let port = Untouched::new();
        let keyless = JevClient::new(None, JevConfig::default(), &dirs)
            .with_endpoint(&port.url)
            .expect("a loopback endpoint");
        assert_eq!(keyless.ask(&search()), Err(Unavailable::NoKey));
        assert_eq!(keyless.check(), Err(Unavailable::NoKey));
        assert!(!port.connected());
    }

    /// Making a client, even with a key, writes nothing and connects to
    /// nothing: only a call does.
    #[test]
    fn a_new_client_leaves_no_trace() {
        let (folder, dirs) = scratch();
        let port = Untouched::new();
        let made = client(&port.url, JevConfig::default(), &dirs);
        let written: Vec<_> = std::fs::read_dir(folder.path())
            .expect("the scratch folder")
            .collect();
        assert!(written.is_empty(), "{written:?}");
        assert!(!port.connected());
        drop(made);
    }

    #[test]
    fn a_question_goes_to_systemone_with_the_key() {
        let (_folder, dirs) = scratch();
        let fake = Fake::answering(vec![Reply::ok(answer("jev-1.14.0", 2563))]);
        let reply = client(&fake.url, JevConfig::default(), &dirs)
            .ask(&search())
            .expect("answered");
        let received = fake.received();
        assert_eq!(received.len(), 1);
        assert_eq!(received[0].method, "POST");
        assert_eq!(received[0].path, "/v1/systemone");
        assert_eq!(
            received[0].header("authorization"),
            Some("Bearer ts_abc123")
        );
        assert_eq!(received[0].header("content-type"), Some("application/json"));
        // The caller's order, as the server received it.
        assert_eq!(String::from_utf8_lossy(&received[0].body), SEARCH_BODY);
        assert_eq!(reply.model, "jev-1.14.0");
        assert_eq!(reply.input_tokens, 2563);
        assert_eq!(reply.answers[0].0, "best");
        assert_eq!(reply.answers[0].1.jev_confidence(), 0.9);
        assert!(reply.seconds > 0.0);
    }

    #[test]
    fn the_answering_model_is_reported() {
        let (_folder, dirs) = scratch();
        let fake = Fake::answering(vec![Reply::ok(answer("jev-1.14.1", 10))]);
        let reply = client(&fake.url, JevConfig::default(), &dirs)
            .ask(&search())
            .expect("answered");
        assert_eq!(reply.model, "jev-1.14.1");
        let sent: serde_json::Value =
            serde_json::from_slice(&fake.received()[0].body).expect("JSON");
        assert_eq!(sent["model"], "jev-1.14.0");
    }

    /// Records `tokens` input tokens this month, as if calls had been
    /// answered.
    fn spent(dirs: &AppDirs, tokens: u64) {
        Ledger::new(dirs)
            .record(SystemTime::now(), "jev-1.14.0", tokens)
            .expect("recorded");
    }

    /// The spec's table: a spend of US$0.042 against three budgets.
    #[test]
    fn the_budget_is_checked_before_sending() {
        for (budget, sent) in [(0.04, false), (0.042, false), (0.05, true)] {
            let (_folder, dirs) = scratch();
            spent(&dirs, 1_000_000);
            let config = JevConfig {
                monthly_budget_usd: budget,
                ..JevConfig::default()
            };
            if sent {
                let fake = Fake::answering(vec![Reply::ok(answer("jev-1.14.0", 10))]);
                assert!(client(&fake.url, config, &dirs).ask(&search()).is_ok());
                assert_eq!(fake.connections(), 1);
            } else {
                let port = Untouched::new();
                assert_eq!(
                    client(&port.url, config, &dirs).ask(&search()),
                    Err(Unavailable::BudgetExceeded {
                        spent_usd: 0.042,
                        budget_usd: budget
                    }),
                    "{budget}"
                );
                assert!(!port.connected());
            }
        }
    }

    #[test]
    fn a_new_month_starts_from_zero() {
        let (_folder, dirs) = scratch();
        // Thirty million tokens, US$1.26, forty days ago: over the default
        // budget, had they been this month's.
        let earlier = SystemTime::now() - Duration::from_secs(40 * 86_400);
        Ledger::new(&dirs)
            .record(earlier, "jev-1.14.0", 30_000_000)
            .expect("recorded");
        let fake = Fake::answering(vec![Reply::ok(answer("jev-1.14.0", 10))]);
        let client = client(&fake.url, JevConfig::default(), &dirs);
        assert_eq!(client.spend().expect("read").input_tokens, 0);
        assert!(client.ask(&search()).is_ok());
    }

    #[cfg(unix)]
    #[test]
    fn a_usage_file_that_cannot_be_read_refuses_the_call() {
        use std::os::unix::fs::PermissionsExt;
        let (_folder, dirs) = scratch();
        spent(&dirs, 10);
        let file = Ledger::new(&dirs).file(SystemTime::now());
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o000)).expect("closed");
        if std::fs::read(&file).is_ok() {
            eprintln!("skipped: this user reads a file closed to it, as root does");
            return;
        }
        let port = Untouched::new();
        assert_eq!(
            client(&port.url, JevConfig::default(), &dirs).ask(&search()),
            Err(Unavailable::BudgetUnknown)
        );
        assert!(!port.connected());
    }

    #[test]
    fn a_reply_appends_one_content_free_line() {
        let (_folder, dirs) = scratch();
        let fake = Fake::answering(vec![Reply::ok(answer("jev-1.14.0", 2563))]);
        let before = SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .expect("after 1970")
            .as_secs();
        client(&fake.url, JevConfig::default(), &dirs)
            .ask(&search())
            .expect("answered");
        let text = std::fs::read_to_string(Ledger::new(&dirs).file(SystemTime::now()))
            .expect("the usage file");
        assert_eq!(text.lines().count(), 1, "{text}");
        let fields: Vec<&str> = text.trim_end_matches('\n').split('\t').collect();
        assert_eq!(fields[1..], ["jev-1.14.0", "2563"]);
        let seconds: u64 = fields[0].parse().expect("unix seconds");
        assert!((before..before + 60).contains(&seconds), "{seconds}");
    }

    /// A usage folder this user cannot write would let every call through
    /// unrecorded, and the budget never refuse: the call is refused before
    /// anything is sent.
    #[cfg(unix)]
    #[test]
    fn a_usage_folder_that_cannot_be_written_refuses_the_call() {
        use std::os::unix::fs::PermissionsExt;
        let (_folder, dirs) = scratch();
        let folder = dirs.data.join("jev-usage");
        std::fs::create_dir_all(&folder).expect("the folder");
        std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o555))
            .expect("read-only");
        if std::fs::write(folder.join("probe"), b"").is_ok() {
            eprintln!("skipped: this user writes into a read-only folder, as root does");
            return;
        }
        let port = Untouched::new();
        let outcome = client(&port.url, JevConfig::default(), &dirs).ask(&search());
        std::fs::set_permissions(&folder, std::fs::Permissions::from_mode(0o755))
            .expect("reopened");
        assert_eq!(outcome, Err(Unavailable::BudgetUnknown));
        assert!(!port.connected());
    }

    /// The same for this month's file alone closed to writing, in a folder
    /// that is not: it reads, so the spend is known, but cannot take a line.
    #[cfg(unix)]
    #[test]
    fn a_usage_file_that_cannot_be_appended_to_refuses_the_call() {
        use std::os::unix::fs::PermissionsExt;
        let (_folder, dirs) = scratch();
        spent(&dirs, 10);
        let file = Ledger::new(&dirs).file(SystemTime::now());
        std::fs::set_permissions(&file, std::fs::Permissions::from_mode(0o444)).expect("closed");
        if std::fs::OpenOptions::new().append(true).open(&file).is_ok() {
            eprintln!("skipped: this user appends to a read-only file, as root does");
            return;
        }
        let port = Untouched::new();
        assert_eq!(
            client(&port.url, JevConfig::default(), &dirs).ask(&search()),
            Err(Unavailable::BudgetUnknown)
        );
        assert!(!port.connected());
    }

    /// A response that was billed is counted, though its answers cannot
    /// be read.
    #[test]
    fn a_billed_reply_counts_even_when_it_cannot_be_read() {
        let (_folder, dirs) = scratch();
        let fake = Fake::answering(vec![Reply::ok(
            r#"{"model":"jev-1.14.0","answers":{},"usage":{"input_tokens":700}}"#,
        )]);
        let client = client(&fake.url, JevConfig::default(), &dirs);
        assert_eq!(client.ask(&search()), Err(Unavailable::Malformed));
        assert_eq!(client.spend().expect("read").input_tokens, 700);
    }

    /// The spec's table of what the server answers, the deadline, and what
    /// the client makes of it.
    #[test]
    fn rate_limits_are_tried_again_within_the_deadline() {
        let rate_limited = Reply::status(429, "{}").header("Retry-After", "0");
        let overloaded = Reply::status(529, "{}").header("Retry-After", "0");
        for (replies, deadline, outcome, requests) in [
            (vec![rate_limited; 3], 20, Unavailable::RateLimited, 3),
            (vec![overloaded; 3], 20, Unavailable::Overloaded, 3),
            (
                vec![Reply::status(429, "{}").header("Retry-After", "30")],
                5,
                Unavailable::RateLimited,
                1,
            ),
            (
                vec![Reply::status(401, "{}")],
                20,
                Unavailable::Unauthorized,
                1,
            ),
            (
                vec![Reply::status(500, "{}")],
                20,
                Unavailable::ServerError { status: 500 },
                1,
            ),
        ] {
            let (_folder, dirs) = scratch();
            let fake = Fake::answering(replies);
            let config = JevConfig {
                deadline: Duration::from_secs(deadline),
                ..JevConfig::default()
            };
            let began = Instant::now();
            let asked = client(&fake.url, config, &dirs).ask(&search());
            assert_eq!(asked, Err(outcome.clone()));
            assert_eq!(fake.received().len(), requests, "{outcome}");
            // Nothing waited: a Retry-After of 0, or a wait past the
            // deadline that was never begun.
            assert!(began.elapsed() < Duration::from_secs(2), "{outcome}");
        }
    }

    #[test]
    fn a_rate_limit_and_then_an_answer_is_answered() {
        let (_folder, dirs) = scratch();
        let fake = Fake::answering(vec![
            Reply::status(429, "{}").header("Retry-After", "0"),
            Reply::ok(answer("jev-1.14.0", 2563)),
        ]);
        let reply = client(&fake.url, JevConfig::default(), &dirs)
            .ask(&search())
            .expect("answered");
        assert_eq!(reply.input_tokens, 2563);
        assert_eq!(fake.received().len(), 2);
        let usage = std::fs::read_to_string(Ledger::new(&dirs).file(SystemTime::now()))
            .expect("the usage file");
        assert_eq!(usage.lines().count(), 1);
    }

    /// A `Retry-After` that is a date is not a whole number of seconds, so
    /// the first wait is half a second.
    #[test]
    fn without_seconds_to_wait_the_first_wait_is_half_a_second() {
        let (_folder, dirs) = scratch();
        let fake = Fake::answering(vec![
            Reply::status(529, "{}").header("Retry-After", "Wed, 21 Oct 2026 07:28:00 GMT"),
            Reply::ok(answer("jev-1.14.0", 1)),
        ]);
        let began = Instant::now();
        client(&fake.url, JevConfig::default(), &dirs)
            .ask(&search())
            .expect("answered");
        let took = began.elapsed();
        assert!(took >= Duration::from_millis(500), "{took:?}");
        assert!(took < Duration::from_secs(5), "{took:?}");
    }

    #[test]
    fn a_retry_after_is_whole_seconds_and_at_most_ten() {
        let after = |value: &str| {
            let response: ureq::Response =
                format!("HTTP/1.1 429 Too Many Requests\r\nRetry-After: {value}\r\n\r\n")
                    .parse()
                    .expect("a response");
            retry_after(&response)
        };
        assert_eq!(after("0"), Some(Duration::ZERO));
        assert_eq!(after("7"), Some(Duration::from_secs(7)));
        assert_eq!(after("30"), Some(Duration::from_secs(10)));
        for unread in ["1.5", "-1", "soon", "Wed, 21 Oct 2026 07:28:00 GMT"] {
            assert_eq!(after(unread), None, "{unread}");
        }
        let bare: ureq::Response = "HTTP/1.1 429 Too Many Requests\r\n\r\n"
            .parse()
            .expect("a response");
        assert_eq!(retry_after(&bare), None);
    }

    #[test]
    fn an_echoed_key_is_hidden_and_a_long_body_cut() {
        let (_folder, dirs) = scratch();
        let echo = format!(
            r#"{{"error":"invalid state","authorization":"Bearer {KEY}","again":"{KEY}"}}"#
        );
        let fake = Fake::answering(vec![Reply::status(422, echo)]);
        let refused = client(&fake.url, JevConfig::default(), &dirs).ask(&search());
        let Err(Unavailable::Rejected { status, detail }) = &refused else {
            panic!("{refused:?}")
        };
        assert_eq!(*status, 422);
        assert!(detail.contains("Bearer ***"), "{detail}");
        assert!(!detail.contains(KEY), "{detail}");

        let fake = Fake::answering(vec![Reply::status(400, "x".repeat(1000))]);
        let refused = client(&fake.url, JevConfig::default(), &dirs).ask(&search());
        let Err(Unavailable::Rejected { status, detail }) = &refused else {
            panic!("{refused:?}")
        };
        assert_eq!(*status, 400);
        assert_eq!(detail.chars().count(), 300);
    }

    #[test]
    fn a_silent_server_times_out() {
        let (_folder, dirs) = scratch();
        let fake = Fake::silent();
        let config = JevConfig {
            read_timeout: Duration::from_millis(200),
            ..JevConfig::default()
        };
        let began = Instant::now();
        let asked = client(&fake.url, config, &dirs).ask(&search());
        assert_eq!(asked, Err(Unavailable::Timeout));
        assert!(
            began.elapsed() < Duration::from_secs(1),
            "{:?}",
            began.elapsed()
        );
        // Not tried again.
        assert_eq!(fake.connections(), 1);
    }

    #[test]
    fn nothing_listening_is_offline() {
        let (_folder, dirs) = scratch();
        let closed = {
            let listener = std::net::TcpListener::bind("127.0.0.1:0").expect("a port");
            format!("http://{}", listener.local_addr().expect("its address"))
        };
        let asked = client(&closed, JevConfig::default(), &dirs).ask(&search());
        assert_eq!(asked, Err(Unavailable::Offline));
    }

    /// What a failure of `kind` that `cause` caused means.
    fn failure(kind: ureq::ErrorKind, cause: std::io::Error) -> Unavailable {
        transport_reason(kind, Some(&cause as &(dyn std::error::Error + 'static)))
    }

    /// A TLS error as ureq passes it on: inside the `io::Error` the
    /// handshake failed with.
    fn handshake(error: rustls::Error) -> std::io::Error {
        std::io::Error::new(std::io::ErrorKind::InvalidData, error)
    }

    #[test]
    fn a_failure_is_read_from_what_caused_it() {
        use rustls::CertificateError;
        use std::io::{Error, ErrorKind as Io};
        use ureq::ErrorKind as Kind;
        for certificate in [
            CertificateError::UnknownIssuer,
            CertificateError::Expired,
            CertificateError::NotValidForName,
        ] {
            let error = handshake(rustls::Error::InvalidCertificate(certificate));
            assert_eq!(
                failure(Kind::ConnectionFailed, error),
                Unavailable::UntrustedCertificate
            );
        }
        // A handshake that failed for another reason says nothing of the
        // certificate.
        let refused = handshake(rustls::Error::AlertReceived(
            rustls::AlertDescription::HandshakeFailure,
        ));
        assert_eq!(
            failure(Kind::ConnectionFailed, refused),
            Unavailable::Offline
        );
        for read in [Io::TimedOut, Io::WouldBlock] {
            assert_eq!(failure(Kind::Io, Error::from(read)), Unavailable::Timeout);
        }
        // A connection that took too long to open is a network problem, not
        // a slow answer.
        assert_eq!(
            failure(Kind::ConnectionFailed, Error::from(Io::TimedOut)),
            Unavailable::Offline
        );
        for down in [Io::ConnectionRefused, Io::ConnectionReset] {
            assert_eq!(
                failure(Kind::ConnectionFailed, Error::from(down)),
                Unavailable::Offline
            );
            assert_eq!(failure(Kind::Io, Error::from(down)), Unavailable::Offline);
        }
        assert_eq!(transport_reason(Kind::Dns, None), Unavailable::Offline);
        assert_eq!(
            transport_reason(Kind::BadStatus, None),
            Unavailable::Malformed
        );
        assert_eq!(
            transport_reason(Kind::BadHeader, None),
            Unavailable::Malformed
        );
    }

    #[test]
    fn a_certificate_concat_does_not_ship_is_refused_once() {
        let (_folder, dirs) = scratch();
        let server = Untrusted::start();
        let asked = client(&server.url, JevConfig::default(), &dirs).ask(&search());
        assert_eq!(asked, Err(Unavailable::UntrustedCertificate));
        assert_eq!(server.connections(), 1);
    }

    #[test]
    fn a_full_client_answers_busy() {
        let (_folder, dirs) = scratch();
        let fake = Fake::answering(vec![
            Reply::ok(answer("jev-1.14.0", 10)).after(Duration::from_secs(1)),
            Reply::ok(answer("jev-1.14.0", 10)),
        ]);
        let config = JevConfig {
            max_in_flight: 1,
            queue_wait: Duration::from_millis(100),
            ..JevConfig::default()
        };
        let client = std::sync::Arc::new(client(&fake.url, config, &dirs));
        let first = {
            let client = std::sync::Arc::clone(&client);
            std::thread::spawn(move || client.ask(&search()))
        };
        // The first call holds the one place from before it connected until
        // its answer, a second from now.
        fake.wait_for_connection();
        assert_eq!(client.ask(&search()), Err(Unavailable::Busy));
        assert_eq!(fake.connections(), 1);
        assert!(first.join().expect("the first call").is_ok());
        // Its place given back, the next call is sent.
        assert!(client.ask(&search()).is_ok());
        assert_eq!(fake.connections(), 2);
    }

    #[test]
    /// A key TypeSafe refused reads as rejected in the status until a
    /// request with it works again; another key is not affected
    /// (jev-mcp-tools, "A refused key"). Its own keys, so no other test's
    /// refusal or success touches them.
    fn a_refused_key_is_reported_until_it_works_again() {
        const REFUSED: &str = "ts_refused_in_this_test";
        const OTHER: &str = "ts_never_refused_in_this_test";
        let (_folder, dirs) = scratch();
        let fake = Fake::answering(vec![
            Reply::status(401, "{}"),
            Reply::ok(answer("jev-1.14.0", 10)),
        ]);
        let refused = JevClient::new(
            Some(Secret::new(REFUSED).expect("a key")),
            JevConfig::default(),
            &dirs,
        )
        .with_endpoint(&fake.url)
        .expect("a loopback endpoint");
        let status_with = |key: &str| {
            crate::secrets::save_jev_key(&dirs, &Secret::new(key).expect("a key")).expect("saved");
            status::status(KeySource::Saved, &JevConfig::default(), &dirs).state
        };
        let rejected = JevState::Disabled {
            reason: Disabled::KeyRejected,
        };

        assert_eq!(refused.ask(&search()), Err(Unavailable::Unauthorized));
        assert_eq!(status_with(REFUSED), rejected);
        assert_eq!(status_with(OTHER), JevState::Enabled);
        assert!(refused.ask(&search()).is_ok());
        assert_eq!(status_with(REFUSED), JevState::Enabled);
        assert!(!KEY_REFUSED_LOG.contains(REFUSED));
    }

    #[test]
    fn a_failed_call_gives_its_place_back() {
        let (_folder, dirs) = scratch();
        let fake = Fake::answering(vec![
            Reply::status(401, "{}"),
            Reply::ok(answer("jev-1.14.0", 10)),
        ]);
        let config = JevConfig {
            max_in_flight: 1,
            queue_wait: Duration::from_millis(100),
            ..JevConfig::default()
        };
        let client = client(&fake.url, config, &dirs);
        assert_eq!(client.ask(&search()), Err(Unavailable::Unauthorized));
        assert!(client.ask(&search()).is_ok());
    }

    #[test]
    fn a_limit_of_none_is_one() {
        let (_folder, dirs) = scratch();
        let fake = Fake::answering(vec![Reply::ok(answer("jev-1.14.0", 10))]);
        let config = JevConfig {
            max_in_flight: 0,
            ..JevConfig::default()
        };
        assert!(client(&fake.url, config, &dirs).ask(&search()).is_ok());
        assert_eq!(fake.connections(), 1);
    }

    /// TypeSafe's list of models, as the spec gives it.
    const MODELS: &str =
        r#"{"models":[{"name":"jev-latest","description":"…","release_date":"2026-10-14"}]}"#;

    #[test]
    fn a_check_lists_the_models_and_records_nothing() {
        let (_folder, dirs) = scratch();
        let fake = Fake::answering(vec![Reply::ok(MODELS)]);
        let checked = client(&fake.url, JevConfig::default(), &dirs).check();
        assert_eq!(checked, Ok(vec!["jev-latest".to_owned()]));
        let received = fake.received();
        assert_eq!(received.len(), 1);
        assert_eq!(received[0].method, "GET");
        assert_eq!(received[0].path, "/v1/models");
        assert_eq!(
            received[0].header("authorization"),
            Some("Bearer ts_abc123")
        );
        assert!(!dirs.data.join("jev-usage").exists());
    }

    #[test]
    fn a_check_is_not_held_to_the_budget() {
        let (_folder, dirs) = scratch();
        spent(&dirs, 1_000_000);
        let fake = Fake::answering(vec![Reply::ok(MODELS)]);
        let config = JevConfig {
            monthly_budget_usd: 0.0,
            ..JevConfig::default()
        };
        let client = client(&fake.url, config, &dirs);
        assert!(matches!(
            client.ask(&search()),
            Err(Unavailable::BudgetExceeded { .. })
        ));
        assert_eq!(client.check(), Ok(vec!["jev-latest".to_owned()]));
        assert_eq!(client.spend().expect("read").input_tokens, 1_000_000);
    }

    #[test]
    fn a_check_with_a_refused_key_is_unauthorized() {
        let (_folder, dirs) = scratch();
        let fake = Fake::answering(vec![Reply::status(401, "{}")]);
        let checked = client(&fake.url, JevConfig::default(), &dirs).check();
        assert_eq!(checked, Err(Unavailable::Unauthorized));
    }

    #[test]
    fn a_check_waits_for_a_place_like_a_question() {
        let (_folder, dirs) = scratch();
        let fake = Fake::answering(vec![
            Reply::ok(answer("jev-1.14.0", 10)).after(Duration::from_secs(1)),
        ]);
        let config = JevConfig {
            max_in_flight: 1,
            queue_wait: Duration::from_millis(100),
            ..JevConfig::default()
        };
        let client = std::sync::Arc::new(client(&fake.url, config, &dirs));
        let first = {
            let client = std::sync::Arc::clone(&client);
            std::thread::spawn(move || client.ask(&search()))
        };
        fake.wait_for_connection();
        assert_eq!(client.check(), Err(Unavailable::Busy));
        assert!(first.join().expect("the question").is_ok());
        assert_eq!(fake.connections(), 1);
    }

    #[test]
    fn the_spend_is_read_without_a_connection() {
        let (_folder, dirs) = scratch();
        spent(&dirs, 1_000_000);
        let port = Untouched::new();
        let spend = client(&port.url, JevConfig::default(), &dirs)
            .spend()
            .expect("read");
        assert_eq!(
            spend,
            Spend {
                month: ledger::month(SystemTime::now()),
                input_tokens: 1_000_000,
                usd: 0.042,
                budget_usd: 1.0,
            }
        );
        assert!(!port.connected());
    }

    /// A redirect names an address the server chose, so it is not followed:
    /// the question and the check each end at the endpoint, unanswered.
    /// Each redirect carries a body that would read as a good answer, so
    /// that reading it would show.
    #[test]
    fn a_redirect_is_not_followed() {
        let (_folder, dirs) = scratch();
        let elsewhere = Untouched::new();
        let location = format!("{}/v1/models", elsewhere.url);
        let endpoint = Fake::answering(vec![
            Reply::status(302, answer("jev-1.14.0", 10)).header("Location", &location),
            Reply::status(302, MODELS).header("Location", &location),
        ]);
        let client = client(&endpoint.url, JevConfig::default(), &dirs);
        assert_eq!(client.ask(&search()), Err(Unavailable::Malformed));
        assert_eq!(client.check(), Err(Unavailable::Malformed));
        let asked = endpoint.received();
        assert_eq!(asked.len(), 2);
        assert_eq!(
            (asked[0].method.as_str(), asked[1].method.as_str()),
            ("POST", "GET")
        );
        assert!(!elsewhere.connected());
        // The answer the redirect carried was not read, so not billed: the
        // usage file the call opened before it was sent has no line.
        assert_eq!(client.spend().expect("read").input_tokens, 0);
        let usage = Ledger::new(&dirs).file(SystemTime::now());
        assert_eq!(std::fs::read_to_string(usage).expect("opened"), "");
    }

    /// A key the server repeats as a model's name is hidden wherever that
    /// name goes: the usage file, the reply and the check.
    #[test]
    fn a_key_echoed_by_the_server_is_hidden() {
        let (_folder, dirs) = scratch();
        let listed = format!(r#"{{"models":[{{"name":"{KEY}"}},{{"name":"v-{KEY}-2"}}]}}"#);
        let fake = Fake::answering(vec![Reply::ok(answer(KEY, 10)), Reply::ok(listed)]);
        let client = client(&fake.url, JevConfig::default(), &dirs);
        assert_eq!(client.ask(&search()).expect("answered").model, "***");
        assert_eq!(
            client.check(),
            Ok(vec!["***".to_owned(), "v-***-2".to_owned()])
        );
        let usage = std::fs::read_to_string(Ledger::new(&dirs).file(SystemTime::now()))
            .expect("the usage file");
        assert!(usage.ends_with("\t***\t10\n"), "{usage}");
        assert!(!usage.contains(KEY), "{usage}");
    }

    /// A name longer than any model's is cut, after the key in it is
    /// hidden, so that the cut cannot leave a part of the key.
    #[test]
    fn a_long_name_from_the_server_is_cut() {
        let (_folder, dirs) = scratch();
        let long = "m".repeat(250);
        let ending_in_the_key = format!("{}{KEY}", "m".repeat(98));
        let listed =
            format!(r#"{{"models":[{{"name":"{long}"}},{{"name":"{ending_in_the_key}"}}]}}"#);
        let fake = Fake::answering(vec![Reply::ok(answer(&long, 10)), Reply::ok(listed)]);
        let client = client(&fake.url, JevConfig::default(), &dirs);
        let cut = "m".repeat(100);
        assert_eq!(client.ask(&search()).expect("answered").model, cut);
        assert_eq!(
            client.check(),
            Ok(vec![cut.clone(), format!("{}**", "m".repeat(98))])
        );
        let usage = std::fs::read_to_string(Ledger::new(&dirs).file(SystemTime::now()))
            .expect("the usage file");
        assert!(usage.ends_with(&format!("\t{cut}\t10\n")), "{usage}");
    }

    /// A key the server spells another way is not rebuilt on its way out:
    /// the usage file writes anything but visible ASCII as `_`, so a name is
    /// written that way before the key in it is hidden, not after.
    #[test]
    fn a_key_spelled_another_way_is_not_rebuilt() {
        for spelled in [KEY.replace('_', " "), KEY.replace('_', "é")] {
            let (_folder, dirs) = scratch();
            let fake = Fake::answering(vec![Reply::ok(answer(&spelled, 10))]);
            let client = client(&fake.url, JevConfig::default(), &dirs);
            let reply = client.ask(&search()).expect("answered");
            assert!(!reply.model.contains(KEY), "{}", reply.model);
            let usage = std::fs::read_to_string(Ledger::new(&dirs).file(SystemTime::now()))
                .expect("the usage file");
            assert!(usage.ends_with("\t***\t10\n"), "{usage}");
        }
    }

    /// When hiding the key leaves it showing - the `***` in its place can
    /// join what is beside it into a key with `*` in it - nothing of the text
    /// is kept but `***`.
    #[test]
    fn a_key_the_mask_would_rebuild_is_withheld_whole() {
        let key = Secret::new("a**").expect("a key");
        assert_eq!(scrubbed("aa**", &key, NAME_LIMIT), "***");
        assert_eq!(scrubbed("b-a**-c", &key, NAME_LIMIT), "b-***-c");
    }

    /// Stable reasons, each a code that does not change, none of them
    /// saying the key.
    #[test]
    fn every_reason_is_one_of_fourteen_codes() {
        let reasons = [
            (Unavailable::UserDisabled, "user_disabled"),
            (Unavailable::NoKey, "no_key"),
            (
                Unavailable::BudgetExceeded {
                    spent_usd: 1.0,
                    budget_usd: 1.0,
                },
                "budget_exceeded",
            ),
            (Unavailable::BudgetUnknown, "budget_unknown"),
            (Unavailable::Busy, "busy"),
            (Unavailable::Offline, "offline"),
            (Unavailable::UntrustedCertificate, "untrusted_certificate"),
            (Unavailable::Timeout, "timeout"),
            (Unavailable::Unauthorized, "unauthorized"),
            (Unavailable::RateLimited, "rate_limited"),
            (Unavailable::Overloaded, "overloaded"),
            (
                Unavailable::Rejected {
                    status: 422,
                    detail: "Bearer ***".to_owned(),
                },
                "rejected",
            ),
            (Unavailable::ServerError { status: 500 }, "server_error"),
            (Unavailable::Malformed, "malformed"),
        ];
        for (reason, code) in &reasons {
            assert_eq!(reason.reason(), *code);
            let text = reason.to_string();
            assert!(!text.is_empty() && !text.contains(KEY), "{text}");
        }
        let codes: std::collections::BTreeSet<_> =
            reasons.iter().map(|(reason, _)| reason.reason()).collect();
        assert_eq!(codes.len(), 14);
    }

    #[test]
    fn the_defaults_pin_a_version_and_a_dollar_a_month() {
        let config = JevConfig::default();
        assert_eq!(config.model, "jev-1.14.0");
        assert_eq!(config.monthly_budget_usd, 1.0);
        assert_eq!(config.connect_timeout, Duration::from_secs(5));
        assert_eq!(config.read_timeout, Duration::from_secs(10));
        assert_eq!(config.deadline, Duration::from_secs(20));
        assert_eq!(config.max_in_flight, 4);
        assert_eq!(config.queue_wait, Duration::from_secs(10));
    }
}
