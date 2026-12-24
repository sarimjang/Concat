// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Honest metric history for imported post numbers: every value is
//! Observed, Carried or Missing, with provenance. A missing value is
//! never zero; only a source that explicitly reports 0 is a real zero.
//! Pure local checks: no network, no account, no statistics claim.

use std::collections::BTreeMap;

/// A countable post metric named by the platform insights fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Metric {
    /// Plays or displays; never a completion count.
    Views,
    /// Counted likes.
    Likes,
    /// Counted replies.
    Replies,
    /// Counted reposts.
    Reposts,
    /// Counted quotes.
    Quotes,
    /// Counted shares.
    Shares,
}

impl Metric {
    /// The old export field name for this metric.
    pub const fn old_name(self) -> &'static str {
        match self {
            Metric::Views => "views",
            Metric::Likes => "likes",
            Metric::Replies => "replies",
            Metric::Reposts => "reposts",
            Metric::Quotes => "quotes",
            Metric::Shares => "shares",
        }
    }

    /// Map an old export field name to a metric, by name. The table is
    /// exactly the platform insights field set: `views`, `likes`,
    /// `replies`, `reposts`, `quotes`, `shares`.
    pub fn from_old_name(name: &str) -> Option<Metric> {
        match name {
            "views" => Some(Metric::Views),
            "likes" => Some(Metric::Likes),
            "replies" => Some(Metric::Replies),
            "reposts" => Some(Metric::Reposts),
            "quotes" => Some(Metric::Quotes),
            "shares" => Some(Metric::Shares),
            _ => None,
        }
    }
}

/// The span a value was measured over.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Window {
    /// Cumulative total since publication; never a window value.
    Lifetime,
    /// Measured over this many hours.
    Hours(u32),
}

/// Stable reference to one observed capture: account and post identity,
/// metric and window, plus the provenance that distinguishes captures.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct CaptureRef {
    /// Account the post belongs to.
    pub account: String,
    /// Post identifier scoped to the account.
    pub post: String,
    /// The measured metric.
    pub metric: Metric,
    /// The span the value was measured over.
    pub window: Window,
    /// Where the value was captured.
    pub source: String,
    /// Capture time in positive Unix seconds.
    pub captured_at: i64,
}

/// A value a source explicitly reported, with its provenance.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Observed {
    /// The reported count; zero here is a real zero.
    pub value: u64,
    /// Where the value was captured.
    pub source: String,
    /// Capture time in positive Unix seconds.
    pub captured_at: i64,
}

/// A value carried forward from an earlier capture, not re-observed.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Carried {
    /// The capture this value came from.
    pub from: CaptureRef,
}

/// A value that was not observed, with its reason. Never zero.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Missing {
    /// Why there is no observed value.
    pub why: &'static str,
}

/// The state of one imported number.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum State {
    /// Explicitly reported by its source at its capture time.
    Observed(Observed),
    /// Carried forward from an earlier capture.
    Carried(Carried),
    /// Not observed; the reason says why.
    Missing(Missing),
}

/// How one field in an old export actually arrived.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InputValue {
    /// The source explicitly reported this count (zero is a real zero).
    Reported(u64),
    /// The exporter prefilled this count without observing it.
    Prefilled(u64),
    /// An earlier capture's value carried forward unchanged.
    CarriedFrom(CaptureRef),
    /// The field was absent in the source.
    Absent,
    /// A non-count scalar; only meaningful for an unknown field.
    Text(String),
}

/// A value kept in the residual because its field is not a known metric.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum ResidualValue {
    /// A count carried in the unknown field.
    Count(u64),
    /// A text scalar carried in the unknown field.
    Text(String),
    /// A carried reference carried in the unknown field.
    Carried(CaptureRef),
    /// The unknown field was present but absent-valued.
    Absent,
}

/// One field of an old export, by its old name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FieldInput {
    /// The field name as written in the old export.
    pub name: String,
    /// How its value arrived.
    pub value: InputValue,
}

/// One capture from one source: an account's post metrics at one time.
/// File names and timestamps are provenance only, never identity.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Capture {
    /// Account the post belongs to; half of the identity.
    pub account: String,
    /// Post identifier scoped to the account; half of the identity.
    pub post: String,
    /// The span every field in this capture was measured over.
    pub window: Window,
    /// Where this capture came from.
    pub source: String,
    /// Capture time in positive Unix seconds, when known.
    pub captured_at: Option<i64>,
    /// Fields as written in the old export, known and unknown alike.
    pub fields: Vec<FieldInput>,
}

/// Why a capture was refused. Nothing is mutated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    /// No account was given.
    BlankAccount,
    /// No post identifier was given.
    BlankPost,
    /// No source was given.
    BlankSource,
    /// A capture time was given but is not positive.
    BadCaptureTime,
    /// A field name was blank.
    BlankFieldName,
    /// A window of zero hours was given.
    BadWindow,
    /// A carried-from reference is blank or timeless.
    BadCarriedFrom,
}

/// One recorded metric value, with the provenance of its import.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Entry {
    /// Account the post belongs to.
    pub account: String,
    /// Post identifier scoped to the account.
    pub post: String,
    /// The measured metric.
    pub metric: Metric,
    /// The span the value was measured over.
    pub window: Window,
    /// Observed, carried or missing.
    pub state: State,
    /// Where this import came from.
    pub source: String,
    /// Import capture time in positive Unix seconds, when known.
    pub captured_at: Option<i64>,
}

impl Entry {
    /// The stable reference to this capture, when it was observed.
    pub fn capture_ref(&self) -> Option<CaptureRef> {
        match &self.state {
            State::Observed(value) => Some(CaptureRef {
                account: self.account.clone(),
                post: self.post.clone(),
                metric: self.metric,
                window: self.window,
                source: value.source.clone(),
                captured_at: value.captured_at,
            }),
            State::Carried(_) | State::Missing(_) => None,
        }
    }
}

/// Every capture of one account, post, metric and window, in order.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Series {
    entries: Vec<Entry>,
}

impl Series {
    /// All captures, ordered by capture time then source.
    pub fn entries(&self) -> &[Entry] {
        &self.entries
    }

    /// The last capture in deterministic order, if any.
    pub fn latest(&self) -> Option<&Entry> {
        self.entries.last()
    }

    /// The current value: the latest capture's value, only when the
    /// latest capture was observed. Carried or missing is not a value.
    pub fn current_value(&self) -> Option<u64> {
        match self.latest().map(|entry| &entry.state) {
            Some(State::Observed(value)) => Some(value.value),
            Some(State::Carried(_) | State::Missing(_)) | None => None,
        }
    }

    /// Observed values only, in capture order.
    pub fn values(&self) -> Vec<u64> {
        self.entries
            .iter()
            .filter_map(|entry| match &entry.state {
                State::Observed(value) => Some(value.value),
                State::Carried(_) | State::Missing(_) => None,
            })
            .collect()
    }
}

/// Where a residual field arrived: identity plus provenance.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct ResidualKey {
    /// Account the post belongs to.
    pub account: String,
    /// Post identifier scoped to the account.
    pub post: String,
    /// The unknown field name, as written.
    pub field: String,
    /// Where this capture came from.
    pub source: String,
    /// Capture time in positive Unix seconds, when known.
    pub captured_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct SeriesKey {
    account: String,
    post: String,
    metric: Metric,
    window: Window,
}

/// All imported metric history, grouped by account and post identity.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct History {
    series: BTreeMap<SeriesKey, Series>,
    residual: BTreeMap<ResidualKey, ResidualValue>,
}

impl History {
    /// Import one capture. Returns true only when something new was
    /// recorded; an exact replay changes nothing.
    ///
    /// # Errors
    /// Refuses a blank identity, source or field name, a non-positive
    /// capture time, a zero-hour window or a malformed carried-from
    /// reference, before recording any part of the capture.
    pub fn import(&mut self, capture: &Capture) -> Result<bool, Refused> {
        validate(capture)?;
        let mut changed = false;
        for field in &capture.fields {
            match Metric::from_old_name(&field.name) {
                Some(metric) => {
                    let entry = Entry {
                        account: capture.account.clone(),
                        post: capture.post.clone(),
                        metric,
                        window: capture.window,
                        state: state_for(capture, &field.value),
                        source: capture.source.clone(),
                        captured_at: capture.captured_at,
                    };
                    let series = self
                        .series
                        .entry(SeriesKey {
                            account: capture.account.clone(),
                            post: capture.post.clone(),
                            metric,
                            window: capture.window,
                        })
                        .or_default();
                    if !series.entries.contains(&entry) {
                        series.entries.push(entry);
                        series.entries.sort_by(|a, b| {
                            (a.captured_at, &a.source, &a.state).cmp(&(
                                b.captured_at,
                                &b.source,
                                &b.state,
                            ))
                        });
                        changed = true;
                    }
                }
                None => {
                    let key = ResidualKey {
                        account: capture.account.clone(),
                        post: capture.post.clone(),
                        field: field.name.clone(),
                        source: capture.source.clone(),
                        captured_at: capture.captured_at,
                    };
                    let value = residual_for(&field.value);
                    if self.residual.insert(key, value.clone()) != Some(value) {
                        changed = true;
                    }
                }
            }
        }
        Ok(changed)
    }

    /// Every capture of one account, post, metric and window.
    pub fn series(
        &self,
        account: &str,
        post: &str,
        metric: Metric,
        window: Window,
    ) -> Option<&Series> {
        self.series.get(&SeriesKey {
            account: account.to_owned(),
            post: post.to_owned(),
            metric,
            window,
        })
    }

    /// The latest state for a window, or Missing when there is none:
    /// a lifetime total never fills a window series.
    pub fn window_state(&self, account: &str, post: &str, metric: Metric, window: Window) -> State {
        if let Some(latest) = self
            .series(account, post, metric, window)
            .and_then(Series::latest)
        {
            return latest.state.clone();
        }
        let lifetime_kept = window != Window::Lifetime
            && self
                .series(account, post, metric, Window::Lifetime)
                .is_some_and(|series| !series.entries().is_empty());
        State::Missing(Missing {
            why: if lifetime_kept {
                "lifetime total does not fill this window"
            } else {
                "no capture for this window"
            },
        })
    }

    /// Unknown fields kept for one account and post, in key order.
    pub fn residual(&self, account: &str, post: &str) -> Vec<(&ResidualKey, &ResidualValue)> {
        self.residual
            .iter()
            .filter(|(key, _)| key.account == account && key.post == post)
            .collect()
    }

    /// Total recorded entries across all series.
    pub fn len(&self) -> usize {
        self.series
            .values()
            .map(|series| series.entries.len())
            .sum()
    }

    /// Whether nothing has been recorded.
    pub fn is_empty(&self) -> bool {
        self.len() == 0 && self.residual.is_empty()
    }
}

fn bad_token(text: &str) -> bool {
    text.is_empty() || text.trim() != text || text.chars().any(char::is_control)
}

fn validate(capture: &Capture) -> Result<(), Refused> {
    if bad_token(&capture.account) {
        return Err(Refused::BlankAccount);
    }
    if bad_token(&capture.post) {
        return Err(Refused::BlankPost);
    }
    if bad_token(&capture.source) {
        return Err(Refused::BlankSource);
    }
    if capture.captured_at.is_some_and(|at| at <= 0) {
        return Err(Refused::BadCaptureTime);
    }
    if capture.window == Window::Hours(0) {
        return Err(Refused::BadWindow);
    }
    for field in &capture.fields {
        if bad_token(&field.name) {
            return Err(Refused::BlankFieldName);
        }
        if let InputValue::CarriedFrom(from) = &field.value
            && (bad_token(&from.account)
                || bad_token(&from.post)
                || bad_token(&from.source)
                || from.captured_at <= 0
                || from.window == Window::Hours(0))
        {
            return Err(Refused::BadCarriedFrom);
        }
    }
    Ok(())
}

fn state_for(capture: &Capture, value: &InputValue) -> State {
    match value {
        InputValue::Reported(count) => match capture.captured_at {
            Some(at) => State::Observed(Observed {
                value: *count,
                source: capture.source.clone(),
                captured_at: at,
            }),
            None => State::Missing(Missing {
                why: "capture time unknown",
            }),
        },
        InputValue::Prefilled(_) => State::Missing(Missing {
            why: "exporter prefilled this value; not observed",
        }),
        InputValue::CarriedFrom(from) => State::Carried(Carried { from: from.clone() }),
        InputValue::Absent => State::Missing(Missing {
            why: "field absent in source",
        }),
        InputValue::Text(_) => State::Missing(Missing {
            why: "non-count value for a count metric",
        }),
    }
}

fn residual_for(value: &InputValue) -> ResidualValue {
    match value {
        InputValue::Reported(count) | InputValue::Prefilled(count) => ResidualValue::Count(*count),
        InputValue::CarriedFrom(from) => ResidualValue::Carried(from.clone()),
        InputValue::Absent => ResidualValue::Absent,
        InputValue::Text(text) => ResidualValue::Text(text.clone()),
    }
}

#[cfg(test)]
mod tests;
