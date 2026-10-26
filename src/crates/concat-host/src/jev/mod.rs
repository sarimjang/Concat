// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Concat's one connection to Jev, TypeSafe's classification model, which
//! answers a question about some state with probabilities rather than
//! text.

use std::fmt;
use std::time::Duration;

mod ledger;
mod wire;

pub use wire::{Answer, JevReply, JevRequest, NoulCriteria, Question};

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
    /// `server_error` or `malformed`.
    pub fn reason(&self) -> &'static str {
        match self {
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
    use super::*;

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
