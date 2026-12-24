// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Authorised local release-metric reports as comparable snapshots.
//!
//! A snapshot is keyed by release identity, metric window, capture time and
//! source. Values with different denominators, organic/paid traffic or
//! window lengths are never added, averaged or ranked together; a metric
//! the report did not provide is [`MetricState::Unknown`], never zero, and
//! a whole-video metric never becomes a per-second curve. The caller
//! supplies already-parsed fields: prefilled or absent values must arrive
//! as [`ReportValue::Prefilled`] / [`ReportValue::Absent`], because only a
//! source-reported value (including a reported zero) is known. Pure local
//! checks: no network, no account operation, no causal claim.

use std::collections::{BTreeMap, BTreeSet};

/// The span a snapshot was measured over.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Window {
    /// Measured over this many hours; 24 hours and 7 days are `Hours(24)`
    /// and `Hours(168)` and never mix.
    Hours(u32),
    /// Cumulative total since publication; never a window value.
    Lifetime,
}

/// What a rate-like value is counted against. Part of the partition key:
/// values over different denominators are never mixed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Denominator {
    /// Per view (play or display).
    Views,
    /// Per impression.
    Impressions,
    /// Per reached account.
    Reach,
}

/// Whether the measured traffic was unpaid or paid. Part of the partition
/// key: organic and paid values are never mixed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Traffic {
    /// Unpaid traffic.
    Organic,
    /// Paid traffic.
    Paid,
}

/// One metric window: span, denominator and traffic together. Two values
/// are comparable only inside the same `MetricWindow`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct MetricWindow {
    /// The span the values were measured over.
    pub span: Window,
    /// The denominator the values are counted against.
    pub denominator: Denominator,
    /// The traffic kind the values came from.
    pub traffic: Traffic,
}

/// A post metric a report may provide.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Metric {
    /// Plays or displays; never a completion count.
    Views,
    /// Counted likes.
    Likes,
    /// Counted shares.
    Shares,
    /// Completions. No view count measures this.
    Completion,
}

/// The state of one metric in a snapshot. `Unknown` is not zero.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MetricState {
    /// Explicitly reported by its source (a reported zero is known).
    Known(u64),
    /// Not provided by the source; never substituted with zero.
    Unknown,
}

/// How one metric in a report actually arrived.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReportValue {
    /// The source explicitly reported this count (zero is a real zero).
    Reported(u64),
    /// The exporter prefilled this count without observing it.
    Prefilled(u64),
    /// The field was absent in the source.
    Absent,
}

/// One authorised local report, already parsed by the caller. This module
/// never reads files, contacts a platform or operates an account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    /// Whether the account holder authorised this local report.
    pub authorised: bool,
    /// Release identity key, or `None` for a historical post not bound to
    /// a finished artifact (topic pool only, never an edit result).
    pub release: Option<u64>,
    /// Account identifier the report belongs to.
    pub account: String,
    /// Post identifier scoped to the account.
    pub post: String,
    /// Span, denominator and traffic every value was measured under.
    pub window: MetricWindow,
    /// Capture time in positive Unix seconds.
    pub captured_at: i64,
    /// Where the report came from; part of the snapshot key.
    pub source: String,
    /// Metric values as they arrived. A later entry for the same metric
    /// replaces an earlier one within this single report.
    pub values: Vec<(Metric, ReportValue)>,
    /// A whole-video average, if the source gave one. It is not a curve.
    pub whole_video_average: Option<u64>,
    /// An explicitly supplied per-second retention curve, if any.
    pub retention_curve: Option<Vec<u64>>,
}

/// Why a report or comparison was refused. Nothing is mutated.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Refused {
    /// The report was not authorised.
    Unauthorised,
    /// No account was given.
    BlankAccount,
    /// No post identifier was given.
    BlankPost,
    /// No source was given.
    BlankSource,
    /// Capture time is not positive Unix seconds.
    BadCaptureTime,
    /// A window of zero hours was given.
    BadWindow,
    /// A release identity of zero was given.
    BadRelease,
    /// An empty retention curve was given.
    BadRetentionCurve,
    /// No snapshots were offered for comparison.
    Empty,
    /// Values measured over different windows were compared.
    DifferentWindow,
    /// Values counted against different denominators were compared.
    DifferentDenominator,
    /// Organic and paid values were compared.
    DifferentTraffic,
    /// A snapshot did not provide the compared metric.
    UnknownMetric,
    /// A snapshot is part of a same-window conflict awaiting review.
    Conflicting,
    /// Only a whole-video metric was provided; no per-second curve exists.
    WholeVideoOnly,
    /// The comparison sum overflowed.
    Overflow,
}

/// One imported snapshot, kept with its provenance. A revision never
/// rewrites an earlier snapshot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    /// Release identity key; `None` for an unbound historical post.
    pub release: Option<u64>,
    /// Account identifier the report belongs to.
    pub account: String,
    /// Post identifier scoped to the account.
    pub post: String,
    /// Span, denominator and traffic the values were measured under.
    pub window: MetricWindow,
    /// Capture time in positive Unix seconds.
    pub captured_at: i64,
    /// Where the report came from.
    pub source: String,
    /// Known metric values only; an absent metric is [`MetricState::Unknown`].
    pub values: BTreeMap<Metric, u64>,
    /// A whole-video average, if the source gave one.
    pub whole_video_average: Option<u64>,
    /// An explicitly supplied per-second retention curve, if any.
    pub retention_curve: Option<Vec<u64>>,
    /// Whether this is the latest capture of its release and window.
    pub latest: bool,
    /// Whether another source disagrees anywhere in the same release
    /// window; kept for review instead of being silently chosen.
    pub needs_review: bool,
}

impl Snapshot {
    /// The state of one metric: known only when the source reported it.
    pub fn value(&self, metric: Metric) -> MetricState {
        match self.values.get(&metric) {
            Some(value) => MetricState::Known(*value),
            None => MetricState::Unknown,
        }
    }

    /// Whether this snapshot belongs to a bound release artifact.
    pub fn is_bound(&self) -> bool {
        self.release.is_some()
    }
}

/// What removing one account removed, and what remains.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemovalReport {
    /// The account that was removed.
    pub account: String,
    /// Snapshots removed for this account.
    pub removed_snapshots: usize,
    /// Derived samples removed: the known metric values of those snapshots.
    pub removed_derived_samples: usize,
    /// Snapshots kept after the removal.
    pub kept_snapshots: usize,
    /// Accounts still present, in sorted order.
    pub kept_accounts: Vec<String>,
}

/// All imported release-metric snapshots, in deterministic order: release,
/// window, capture time, then source.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ReleaseMetrics {
    snapshots: Vec<Snapshot>,
}

impl ReleaseMetrics {
    /// Import one authorised report. Returns true only when a new snapshot
    /// was recorded; an exact replay changes nothing.
    ///
    /// # Errors
    /// Refuses an unauthorised report and malformed identity, window or
    /// capture time before recording any part of the report.
    pub fn import(&mut self, report: &Report) -> Result<bool, Refused> {
        validate(report)?;
        let mut values = BTreeMap::new();
        for (metric, value) in &report.values {
            match value {
                ReportValue::Reported(count) => {
                    values.insert(*metric, *count);
                }
                ReportValue::Prefilled(_) | ReportValue::Absent => {
                    values.remove(metric);
                }
            }
        }
        let candidate = Snapshot {
            release: report.release,
            account: report.account.clone(),
            post: report.post.clone(),
            window: report.window,
            captured_at: report.captured_at,
            source: report.source.clone(),
            values,
            whole_video_average: report.whole_video_average,
            retention_curve: report.retention_curve.clone(),
            latest: false,
            needs_review: false,
        };
        if self
            .snapshots
            .iter()
            .any(|kept| same_content(kept, &candidate))
        {
            return Ok(false);
        }
        self.snapshots.push(candidate);
        self.refresh();
        Ok(true)
    }

    /// Every snapshot, ordered by release, window, capture time, source.
    pub fn snapshots(&self) -> &[Snapshot] {
        &self.snapshots
    }

    /// Total recorded snapshots.
    pub fn len(&self) -> usize {
        self.snapshots.len()
    }

    /// Whether nothing has been recorded.
    pub fn is_empty(&self) -> bool {
        self.snapshots.is_empty()
    }

    /// The current value of one metric in one release window: the latest
    /// capture's value, only when every latest capture agrees on a known
    /// value and none awaits conflict review. Missing, or a conflict
    /// anywhere in the window (across capture times and sources), stays
    /// unknown; the conflicting snapshots themselves remain for review.
    pub fn value(
        &self,
        release: Option<u64>,
        window: &MetricWindow,
        metric: Metric,
    ) -> MetricState {
        let mut states: Vec<MetricState> = Vec::new();
        for snapshot in &self.snapshots {
            if snapshot.release == release && snapshot.window == *window && snapshot.latest {
                if snapshot.needs_review {
                    return MetricState::Unknown;
                }
                let state = snapshot.value(metric);
                if !states.contains(&state) {
                    states.push(state);
                }
            }
        }
        match states.as_slice() {
            [MetricState::Known(value)] => MetricState::Known(*value),
            _ => MetricState::Unknown,
        }
    }

    /// Latest snapshots bound to a release artifact: the edit results.
    /// Unbound historical posts never appear here.
    pub fn edit_results(&self) -> Vec<&Snapshot> {
        self.snapshots
            .iter()
            .filter(|snapshot| snapshot.is_bound() && snapshot.latest)
            .collect()
    }

    /// Latest snapshots not bound to any artifact: for choosing a topic
    /// only, never as an edit's performance.
    pub fn topic_pool(&self) -> Vec<&Snapshot> {
        self.snapshots
            .iter()
            .filter(|snapshot| !snapshot.is_bound() && snapshot.latest)
            .collect()
    }

    /// Remove one account's imported snapshots and their derived samples
    /// (their known metric values), and report what was removed and kept.
    ///
    /// # Errors
    /// Refuses a blank account name.
    pub fn remove_account(&mut self, account: &str) -> Result<RemovalReport, Refused> {
        if bad_token(account) {
            return Err(Refused::BlankAccount);
        }
        let mut removed_snapshots = 0;
        let mut removed_derived_samples = 0;
        self.snapshots.retain(|snapshot| {
            if snapshot.account == account {
                removed_snapshots += 1;
                removed_derived_samples += snapshot.values.len();
                false
            } else {
                true
            }
        });
        self.refresh();
        let kept_accounts: Vec<String> = self
            .snapshots
            .iter()
            .map(|snapshot| snapshot.account.clone())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();
        Ok(RemovalReport {
            account: account.to_owned(),
            removed_snapshots,
            removed_derived_samples,
            kept_snapshots: self.snapshots.len(),
            kept_accounts,
        })
    }

    fn refresh(&mut self) {
        self.snapshots.sort_by(|a, b| {
            (
                a.release,
                a.window,
                a.captured_at,
                &a.source,
                &a.account,
                &a.post,
                &a.values,
                a.whole_video_average,
                &a.retention_curve,
            )
                .cmp(&(
                    b.release,
                    b.window,
                    b.captured_at,
                    &b.source,
                    &b.account,
                    &b.post,
                    &b.values,
                    b.whole_video_average,
                    &b.retention_curve,
                ))
        });
        let mut latest_at: BTreeMap<(Option<u64>, MetricWindow), i64> = BTreeMap::new();
        for snapshot in &self.snapshots {
            let key = (snapshot.release, snapshot.window);
            let slot = latest_at.entry(key).or_insert(snapshot.captured_at);
            *slot = (*slot).max(snapshot.captured_at);
        }
        // Conflict scope is the whole release window, across capture
        // times: snapshots from different sources (or one source at one
        // capture time) that disagree on a value both provided conflict,
        // and all of them are kept and marked for review instead of one
        // being chosen. A later capture from the same source is a
        // revision, not a conflict.
        let mut conflicted = vec![false; self.snapshots.len()];
        for i in 0..self.snapshots.len() {
            for j in i + 1..self.snapshots.len() {
                if pair_conflicts(&self.snapshots[i], &self.snapshots[j]) {
                    conflicted[i] = true;
                    conflicted[j] = true;
                }
            }
        }
        for (snapshot, review) in self.snapshots.iter_mut().zip(conflicted) {
            snapshot.latest =
                latest_at[&(snapshot.release, snapshot.window)] == snapshot.captured_at;
            snapshot.needs_review = review;
        }
    }
}

/// Whether two snapshots, checked in both directions, both provide a
/// metric with different values. A metric only one of them provides is
/// not a disagreement.
fn values_disagree(a: &Snapshot, b: &Snapshot) -> bool {
    a.values
        .iter()
        .any(|(metric, value)| b.values.get(metric).is_some_and(|other| other != value))
        || b.values
            .iter()
            .any(|(metric, value)| a.values.get(metric).is_some_and(|other| other != value))
}

/// Whether two snapshots of one release window must both await review:
/// they disagree, and they are not the same source revising its own
/// earlier capture.
fn pair_conflicts(a: &Snapshot, b: &Snapshot) -> bool {
    a.release == b.release
        && a.account == b.account
        && a.post == b.post
        && a.window == b.window
        && !(a.source == b.source && a.captured_at != b.captured_at)
        && values_disagree(a, b)
}

/// Average one metric over snapshots that share a window, denominator and
/// traffic, and that all provided the metric. Revisions of one key
/// (release, account, post, window, source) count once, through their
/// latest capture, so a superseded snapshot is never averaged twice.
///
/// # Errors
/// Refuses an empty set, different windows, denominators or traffic, a
/// missing metric, or a snapshot awaiting conflict review.
pub fn average_of(snapshots: &[&Snapshot], metric: Metric) -> Result<u64, Refused> {
    let first = snapshots.first().ok_or(Refused::Empty)?;
    for snapshot in &snapshots[1..] {
        if snapshot.window.span != first.window.span {
            return Err(Refused::DifferentWindow);
        }
        if snapshot.window.denominator != first.window.denominator {
            return Err(Refused::DifferentDenominator);
        }
        if snapshot.window.traffic != first.window.traffic {
            return Err(Refused::DifferentTraffic);
        }
    }
    if snapshots.iter().any(|snapshot| snapshot.needs_review) {
        return Err(Refused::Conflicting);
    }
    let mut latest_per_key: BTreeMap<SeriesKey<'_>, &Snapshot> = BTreeMap::new();
    for snapshot in snapshots {
        let key = SeriesKey {
            release: snapshot.release,
            account: snapshot.account.as_str(),
            post: snapshot.post.as_str(),
            window: snapshot.window,
            source: snapshot.source.as_str(),
        };
        match latest_per_key.get(&key) {
            Some(kept) if kept.captured_at >= snapshot.captured_at => {}
            _ => {
                latest_per_key.insert(key, snapshot);
            }
        }
    }
    let selected: Vec<&Snapshot> = latest_per_key.into_values().collect();
    let mut total: u128 = 0;
    for snapshot in &selected {
        match snapshot.value(metric) {
            MetricState::Known(value) => {
                total = total
                    .checked_add(u128::from(value))
                    .ok_or(Refused::Overflow)?;
            }
            MetricState::Unknown => return Err(Refused::UnknownMetric),
        }
    }
    u64::try_from(total / selected.len() as u128).map_err(|_| Refused::Overflow)
}

/// One import series: the snapshots a single source captured for one post
/// in one window. Only its latest capture enters an average.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct SeriesKey<'a> {
    release: Option<u64>,
    account: &'a str,
    post: &'a str,
    window: MetricWindow,
    source: &'a str,
}

/// The explicitly supplied per-second retention curve of a snapshot.
///
/// # Errors
/// Refuses [`Refused::WholeVideoOnly`] when the source provided no curve:
/// a whole-video metric is never interpolated into per-second drop.
pub fn per_second_retention(snapshot: &Snapshot) -> Result<&[u64], Refused> {
    match &snapshot.retention_curve {
        Some(curve) => Ok(curve),
        None => Err(Refused::WholeVideoOnly),
    }
}

fn same_content(a: &Snapshot, b: &Snapshot) -> bool {
    a.release == b.release
        && a.account == b.account
        && a.post == b.post
        && a.window == b.window
        && a.captured_at == b.captured_at
        && a.source == b.source
        && a.values == b.values
        && a.whole_video_average == b.whole_video_average
        && a.retention_curve == b.retention_curve
}

fn bad_token(text: &str) -> bool {
    text.is_empty() || text.trim() != text || text.chars().any(char::is_control)
}

fn validate(report: &Report) -> Result<(), Refused> {
    if !report.authorised {
        return Err(Refused::Unauthorised);
    }
    if report.release == Some(0) {
        return Err(Refused::BadRelease);
    }
    if bad_token(&report.account) {
        return Err(Refused::BlankAccount);
    }
    if bad_token(&report.post) {
        return Err(Refused::BlankPost);
    }
    if bad_token(&report.source) {
        return Err(Refused::BlankSource);
    }
    if report.captured_at <= 0 {
        return Err(Refused::BadCaptureTime);
    }
    if report.window.span == Window::Hours(0) {
        return Err(Refused::BadWindow);
    }
    if report
        .retention_curve
        .as_ref()
        .is_some_and(|curve| curve.is_empty())
    {
        return Err(Refused::BadRetentionCurve);
    }
    Ok(())
}

#[cfg(test)]
mod tests;
