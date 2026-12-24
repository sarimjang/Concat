// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! Desktop-only non-secret policy. Not used by the existing headless client.
//! Persistence is independent of general settings and credentials. Mutations
//! serialize disk work, while snapshots use only a separate short state lock.

use std::fmt;
use std::fs::{self, OpenOptions};
use std::io::{ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};

use serde::{Deserialize, Serialize};

use crate::dirs::AppDirs;

/// The two non-secret fields owned by `jev-policy.json`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields, rename_all = "camelCase")]
pub struct DesktopPolicy {
    /// Permission for desktop searches, distinct from key/budget availability.
    pub enabled: bool,
    /// Finite, non-negative local monthly spending estimate; zero blocks asks.
    pub monthly_budget_usd: f64,
}

impl Default for DesktopPolicy {
    fn default() -> Self {
        Self {
            enabled: false,
            monthly_budget_usd: 1.0,
        }
    }
}

/// Stable, non-secret categories; never retains input bytes or I/O messages.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DesktopError {
    /// Stored content is not the supported policy object.
    InvalidPolicy,
    /// The policy could not be read.
    Read,
    /// Policy persistence failed.
    Write,
    /// A credential mutation failed or unwound.
    KeyWrite,
    /// An edit was refused without changing effective or saved policy.
    InvalidBudget,
    /// The generation cannot advance safely; restart is required.
    GenerationExhausted,
    /// Another mutation already owns the operation gate; no write was attempted.
    Busy,
}

impl fmt::Display for DesktopError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if *self == Self::Busy {
            return f
                .write_str("Another Jev settings operation is pending; no change was accepted.");
        }
        if *self == Self::InvalidBudget {
            return f.write_str("Budget must be finite and non-negative; the saved and effective policies are unchanged.");
        }
        f.write_str("Jev policy operation failed; this process is disabled. Restart reloads the on-disk policy and may enable Jev again.")
    }
}

impl std::error::Error for DesktopError {}

/// A coherent, non-secret view of the control's current state.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DesktopSnapshot {
    /// Effective policy: disabled while pending or failure-latched.
    pub policy: DesktopPolicy,
    /// Monotonic invalidation identity; never persisted or sent over RPC.
    pub generation: u64,
    /// Persistence is in progress, with search admission closed.
    pub mutation_pending: bool,
    /// Only a successful explicit policy save can restore permission.
    pub failure_latched: bool,
    /// Stable failure category, without input bytes or private error text.
    pub error: Option<DesktopError>,
}

/// Share one instance in an Arc. The short state lock claims one operation;
/// blocking callers wait on a condition variable, never across filesystem work.
pub struct DesktopControl {
    path: PathBuf,
    mutation_finished: Condvar,
    state: Mutex<DesktopSnapshot>,
    gui_work: super::search::Asking,
    api_work: super::search::Asking,
    check_taken: AtomicBool,
}

const _: () = {
    const fn shared<T: Send + Sync>() {}
    shared::<DesktopControl>();
};

impl DesktopControl {
    /// Only reads jev-policy.json, never credentials. Load errors are available
    /// in snapshot and latch disabled/budget zero rather than a default allowance.
    pub fn load(dirs: &AppDirs) -> Self {
        let path = dirs.config.join("jev-policy.json");
        let loaded = load_policy(&path);
        let error = loaded.as_ref().err().copied();
        Self {
            path,
            mutation_finished: Condvar::new(),
            gui_work: super::search::Asking::default(),
            api_work: super::search::Asking::default(),
            check_taken: AtomicBool::new(false),
            state: Mutex::new(DesktopSnapshot {
                policy: loaded.unwrap_or(DesktopPolicy {
                    enabled: false,
                    monthly_budget_usd: 0.0,
                }),
                generation: 0,
                mutation_pending: false,
                failure_latched: error.is_some(),
                error,
            }),
        }
    }

    // The stored policy is the last successfully loaded/saved value; only the
    // snapshot projection masks enablement. No callback runs under this lock.
    fn state(&self) -> MutexGuard<'_, DesktopSnapshot> {
        self.state
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }

    /// Read effective state without waiting on filesystem work.
    pub fn snapshot(&self) -> DesktopSnapshot {
        let mut snapshot = *self.state();
        if snapshot.mutation_pending || snapshot.failure_latched {
            snapshot.policy.enabled = false;
        }
        snapshot
    }

    fn claim(state: &mut DesktopSnapshot) -> Result<u64, DesktopError> {
        if state.mutation_pending {
            return Err(DesktopError::Busy);
        }
        let Some(next) = state.generation.checked_add(1) else {
            state.failure_latched = true;
            state.error = Some(DesktopError::GenerationExhausted);
            return Err(DesktopError::GenerationExhausted);
        };
        state.generation = next;
        state.mutation_pending = true;
        Ok(next)
    }

    fn begin(&self, failure: DesktopError) -> Result<Mutation<'_>, DesktopError> {
        let mut state = self
            .mutation_finished
            .wait_while(self.state(), |state| state.mutation_pending)
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let generation = Self::claim(&mut state)?;
        Ok(Mutation {
            control: self,
            generation,
            failure,
            finished: false,
        })
    }

    // The monotonically increasing generation is also the operation identity.
    // A stale guard may never clear or publish over a newer owner's operation.
    fn finish_operation(
        &self,
        generation: u64,
        result: Result<(), DesktopError>,
        policy: Option<DesktopPolicy>,
    ) -> Result<(), DesktopError> {
        let mut state = self.state();
        if !state.mutation_pending || state.generation != generation {
            return Err(DesktopError::Busy);
        }
        state.mutation_pending = false;
        match result {
            Ok(()) => {
                if let Some(policy) = policy {
                    state.policy = policy;
                    state.failure_latched = false;
                    state.error = None;
                }
            }
            Err(error) => {
                state.failure_latched = true;
                state.error = Some(error);
            }
        }
        drop(state);
        self.mutation_finished.notify_all();
        result
    }

    /// Writes only the policy via unique create_new staging and rename.
    /// A successful explicit save is the only operation that clears a latch.
    /// Invalid edits do not start a mutation or change the effective policy.
    pub fn save_policy(&self, policy: DesktopPolicy) -> Result<(), DesktopError> {
        if !valid_budget(policy.monthly_budget_usd) {
            return Err(DesktopError::InvalidBudget);
        }
        let mutation = self.begin(DesktopError::Write)?;
        let result = write_policy(&self.path, policy);
        mutation.finish(result, Some(policy))
    }

    /// Future callers perform private credential writes in this serialized hook.
    /// Begin advances generation/disables use before invoking the callback;
    /// success retains the last saved policy and never clears a failure latch.
    /// The callback must not recursively invoke a mutation on this control.
    /// Unwinding latches failure and clears pending before the panic propagates.
    pub fn mutate_key<F>(&self, write: F) -> Result<(), DesktopError>
    where
        F: FnOnce() -> Result<(), DesktopError>,
    {
        let mutation = self.begin(DesktopError::KeyWrite)?;
        let result = write().map_err(|_| DesktopError::KeyWrite);
        mutation.finish(result, None)
    }
}

/// An accepted policy edit, moved into its worker before execution.
/// Non-cloneable and Send; dropping it must fail closed even if spawning fails.
pub struct PolicyMutation {
    operation: OwnedMutation,
    policy: DesktopPolicy,
}

/// An accepted credential operation; its callback runs only when consumed.
pub struct KeyMutation {
    operation: OwnedMutation,
}

// Owns no MutexGuard. It can cross threads and keeps the control alive when
// the settings window closes. Both run() and Drop complete only this identity.
struct OwnedMutation {
    control: Arc<DesktopControl>,
    generation: u64,
    failure: DesktopError,
    finished: bool,
}

impl OwnedMutation {
    fn finish(
        mut self,
        result: Result<(), DesktopError>,
        policy: Option<DesktopPolicy>,
    ) -> Result<(), DesktopError> {
        let result = self
            .control
            .finish_operation(self.generation, result, policy);
        self.finished = true;
        result
    }
}

impl Drop for OwnedMutation {
    fn drop(&mut self) {
        if !self.finished {
            let _ = self
                .control
                .finish_operation(self.generation, Err(self.failure), None);
        }
    }
}

impl PolicyMutation {
    /// The generation invalidated synchronously when this edit was accepted.
    pub fn generation(&self) -> u64 {
        self.operation.generation
    }

    /// Persist the accepted edit outside the state lock.
    pub fn run(self) -> Result<(), DesktopError> {
        let result = write_policy(&self.operation.control.path, self.policy);
        self.operation.finish(result, Some(self.policy))
    }
}

impl KeyMutation {
    /// The generation invalidated synchronously when this operation was accepted.
    pub fn generation(&self) -> u64 {
        self.operation.generation
    }

    /// Execute a future caller's private write outside the state lock.
    /// Do not recursively call blocking mutation helpers on this control.
    pub fn run<F>(self, write: F) -> Result<(), DesktopError>
    where
        F: FnOnce() -> Result<(), DesktopError>,
    {
        let result = write().map_err(|_| DesktopError::KeyWrite);
        self.operation.finish(result, None)
    }
}

impl DesktopControl {
    /// Accept an enable edit synchronously without waiting for another mutation.
    /// Retain the last loaded/saved budget, not a caller's stale draft.
    pub fn begin_enabled(self: &Arc<Self>, enabled: bool) -> Result<PolicyMutation, DesktopError> {
        let mut state = self.state();
        let policy = DesktopPolicy {
            enabled,
            monthly_budget_usd: state.policy.monthly_budget_usd,
        };
        let generation = Self::claim(&mut state)?;
        Ok(PolicyMutation {
            operation: OwnedMutation {
                control: Arc::clone(self),
                generation,
                failure: DesktopError::Write,
                finished: false,
            },
            policy,
        })
    }

    /// Accept a budget edit, preserving effective enablement (including a latch).
    pub fn begin_budget(self: &Arc<Self>, budget: f64) -> Result<PolicyMutation, DesktopError> {
        if !valid_budget(budget) {
            return Err(DesktopError::InvalidBudget);
        }
        let mut state = self.state();
        let policy = DesktopPolicy {
            enabled: state.policy.enabled && !state.failure_latched && !state.mutation_pending,
            monthly_budget_usd: budget,
        };
        let generation = Self::claim(&mut state)?;
        Ok(PolicyMutation {
            operation: OwnedMutation {
                control: Arc::clone(self),
                generation,
                failure: DesktopError::Write,
                finished: false,
            },
            policy,
        })
    }

    /// Close admission before handing the accepted credential operation to a worker.
    pub fn begin_key(self: &Arc<Self>) -> Result<KeyMutation, DesktopError> {
        let generation = Self::claim(&mut self.state())?;
        Ok(KeyMutation {
            operation: OwnedMutation {
                control: Arc::clone(self),
                generation,
                failure: DesktopError::KeyWrite,
                finished: false,
            },
        })
    }
}

#[cfg(test)]
#[path = "desktop_owned_mutation_tests.rs"]
mod owned_mutation_tests;

/// Which independently bounded desktop search consumer owns a worker.
#[derive(Clone, Copy, Debug)]
pub enum SearchConsumer {
    /// Searches started by the desktop library UI.
    Gui,
    /// Searches requested through the embedded window API.
    Api,
}

/// Opaque capture taken BEFORE loading a credential. Binding never recaptures it.
/// Contains no credential. Its generation and policy can never be refreshed.
#[derive(Clone)]
pub struct DesktopCapture {
    control: Arc<DesktopControl>,
    generation: u64,
    policy: DesktopPolicy,
}

/// Owned, non-cloneable reservation, moved into a worker before it is spawned.
/// Retains its pool place until actual worker completion, including publication.
/// A borrow authorizes only one operation, even across simultaneous callers.
pub struct DesktopWork {
    capture: DesktopCapture,
    purpose: Purpose,
    used: AtomicBool,
    _place: Option<super::search::Place>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Purpose {
    Search,
    Check,
}

/// Constructed under the state lock: this marker is the linearization point
/// allowing one HTTP attempt. It does not promise to recall an admitted send.
pub(super) struct Admission;

impl Drop for DesktopWork {
    fn drop(&mut self) {
        if self.purpose == Purpose::Check {
            self.capture
                .control
                .check_taken
                .store(false, Ordering::Release);
        }
    }
}

impl DesktopControl {
    /// Capture before credential loading. A disabled control can still supply
    /// an explicit check ticket; pending mutations cannot supply any ticket.
    pub fn capture(self: &Arc<Self>) -> Result<DesktopCapture, super::Unavailable> {
        let state = self.state();
        if state.mutation_pending || state.error == Some(DesktopError::GenerationExhausted) {
            return Err(disabled_or_busy(&state));
        }
        let mut policy = state.policy;
        if state.failure_latched {
            policy.enabled = false;
        }
        Ok(DesktopCapture {
            control: Arc::clone(self),
            generation: state.generation,
            policy,
        })
    }
}

impl DesktopCapture {
    /// The immutable identity captured before loading the credential.
    pub fn generation(&self) -> u64 {
        self.generation
    }
    /// Effective policy at capture time, not a refresh of current settings.
    pub fn policy(&self) -> DesktopPolicy {
        self.policy
    }

    /// Reserve before spawning, once per entire search worker (not per retry).
    pub fn reserve_search(
        &self,
        consumer: SearchConsumer,
    ) -> Result<DesktopWork, super::Unavailable> {
        let state = self.control.state();
        self.validate(&state, Purpose::Search)?;
        let pool = match consumer {
            SearchConsumer::Gui => &self.control.gui_work,
            SearchConsumer::Api => &self.control.api_work,
        };
        let place = pool.take().ok_or(super::Unavailable::Busy)?;
        Ok(DesktopWork {
            capture: self.clone(),
            purpose: Purpose::Search,
            used: AtomicBool::new(false),
            _place: Some(place),
        })
    }

    /// Called only for an explicit settings action. The owned reservation is
    /// also the check authority; closing a sheet must not drop a worker's copy.
    pub fn reserve_check(&self) -> Result<DesktopWork, super::Unavailable> {
        let state = self.control.state();
        self.validate(&state, Purpose::Check)?;
        self.control
            .check_taken
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .map_err(|_| super::Unavailable::Busy)?;
        Ok(DesktopWork {
            capture: self.clone(),
            purpose: Purpose::Check,
            used: AtomicBool::new(false),
            _place: None,
        })
    }

    /// Consumers recheck before publishing, even after a successful client call.
    pub fn ensure_current(&self) -> Result<(), super::Unavailable> {
        self.validate(&self.control.state(), Purpose::Check)
    }

    fn validate(
        &self,
        state: &DesktopSnapshot,
        purpose: Purpose,
    ) -> Result<(), super::Unavailable> {
        if self.generation != state.generation
            || state.mutation_pending
            || state.error == Some(DesktopError::GenerationExhausted)
            || (purpose == Purpose::Search && (!state.policy.enabled || state.failure_latched))
        {
            return Err(disabled_or_busy(state));
        }
        Ok(())
    }

    pub(super) fn authorize(
        &self,
        work: &DesktopWork,
        purpose: Purpose,
    ) -> Result<(), super::Unavailable> {
        let state = self.control.state();
        self.validate(&state, purpose)?;
        if !Arc::ptr_eq(&self.control, &work.capture.control)
            || self.generation != work.capture.generation
            || purpose != work.purpose
        {
            return Err(disabled_or_busy(&state));
        }
        work.used
            .compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire)
            .map_err(|_| disabled_or_busy(&state))?;
        Ok(())
    }

    pub(super) fn admit(&self, purpose: Purpose) -> Result<Admission, super::Unavailable> {
        let state = self.control.state();
        self.validate(&state, purpose)?;
        // The marker is issued while the same lock used by begin() is held.
        Ok(Admission)
    }

    pub(super) fn ensure_search_current(&self) -> Result<(), super::Unavailable> {
        self.validate(&self.control.state(), Purpose::Search)
    }

    pub(super) fn refusal(&self) -> super::Unavailable {
        disabled_or_busy(&self.control.state())
    }
}

fn disabled_or_busy(state: &DesktopSnapshot) -> super::Unavailable {
    // Match snapshot's EFFECTIVE enable flag, not the retained saved flag:
    // begin() temporarily disables use while mutation I/O is pending.
    if !state.policy.enabled || state.failure_latched || state.mutation_pending {
        super::Unavailable::UserDisabled
    } else {
        super::Unavailable::Busy
    }
}

/// Borrowed guard for the legacy blocking helpers, including callback unwind.
struct Mutation<'a> {
    control: &'a DesktopControl,
    generation: u64,
    failure: DesktopError,
    finished: bool,
}

impl Mutation<'_> {
    fn finish(
        mut self,
        result: Result<(), DesktopError>,
        policy: Option<DesktopPolicy>,
    ) -> Result<(), DesktopError> {
        let result = self
            .control
            .finish_operation(self.generation, result, policy);
        self.finished = true;
        result
    }
}

impl Drop for Mutation<'_> {
    fn drop(&mut self) {
        if !self.finished {
            let _ = self
                .control
                .finish_operation(self.generation, Err(self.failure), None);
        }
    }
}

fn valid_budget(budget: f64) -> bool {
    budget.is_finite() && budget >= 0.0
}

fn load_policy(path: &Path) -> Result<DesktopPolicy, DesktopError> {
    let bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == ErrorKind::NotFound => return Ok(DesktopPolicy::default()),
        Err(_) => return Err(DesktopError::Read),
    };
    // Require an object explicitly: serde's struct visitor also accepts arrays.
    if !matches!(
        bytes.iter().find(|byte| !byte.is_ascii_whitespace()),
        Some(b'{')
    ) {
        return Err(DesktopError::InvalidPolicy);
    }
    let policy: DesktopPolicy =
        serde_json::from_slice(&bytes).map_err(|_| DesktopError::InvalidPolicy)?;
    if !valid_budget(policy.monthly_budget_usd) {
        return Err(DesktopError::InvalidPolicy);
    }
    Ok(policy)
}

static STAGING_SEQUENCE: AtomicU64 = AtomicU64::new(0);

struct Staging(Option<PathBuf>);

impl Drop for Staging {
    fn drop(&mut self) {
        // Cleanup is best-effort only; the primary write error is returned.
        // This guard is created only after create_new succeeds for our file.
        if let Some(path) = &self.0 {
            let _ = fs::remove_file(path);
        }
    }
}

fn write_policy(path: &Path, policy: DesktopPolicy) -> Result<(), DesktopError> {
    let bytes = serde_json::to_vec(&policy).map_err(|_| DesktopError::Write)?;
    let parent = path.parent().ok_or(DesktopError::Write)?;
    fs::create_dir_all(parent).map_err(|_| DesktopError::Write)?;
    // Bound collision retries; never truncate or clean up a pre-existing file.
    for _ in 0..128 {
        let sequence = STAGING_SEQUENCE
            .fetch_update(Ordering::Relaxed, Ordering::Relaxed, |n| n.checked_add(1))
            .map_err(|_| DesktopError::Write)?;
        let staging_path = parent.join(format!(
            "jev-policy.json.{}.{sequence}.part",
            std::process::id()
        ));
        let mut options = OpenOptions::new();
        options.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let mut file = match options.open(&staging_path) {
            Ok(file) => file,
            Err(error) if error.kind() == ErrorKind::AlreadyExists => continue,
            Err(_) => return Err(DesktopError::Write),
        };
        let mut staging = Staging(Some(staging_path.clone()));
        let written = file.write_all(&bytes).and_then(|()| file.sync_all());
        drop(file);
        written.map_err(|_| DesktopError::Write)?;
        fs::rename(&staging_path, path).map_err(|_| DesktopError::Write)?;
        // The old staging pathname is no longer ours after rename.
        staging.0 = None;
        return Ok(());
    }
    Err(DesktopError::Write)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::sync::{Arc, mpsc};
    use std::time::Duration;

    fn fixture() -> (tempfile::TempDir, AppDirs) {
        let root = tempfile::tempdir().unwrap();
        let dirs = AppDirs::under(root.path());
        fs::create_dir_all(&dirs.config).unwrap();
        (root, dirs)
    }

    fn policy(enabled: bool, budget: f64) -> DesktopPolicy {
        DesktopPolicy {
            enabled,
            monthly_budget_usd: budget,
        }
    }

    fn seeded(dirs: &AppDirs) -> DesktopControl {
        fs::write(
            dirs.config.join("jev-policy.json"),
            br#"{"enabled":true,"monthlyBudgetUsd":0.04}"#,
        )
        .unwrap();
        DesktopControl::load(dirs)
    }

    #[test]
    fn desktop_default_off_upgrade_keeps_saved_key_and_settings() {
        let (_root, dirs) = fixture();
        let key = crate::secrets::Secret::new("ts_fake_upgrade_saved_key").unwrap();
        crate::secrets::save_jev_key(&dirs, &key).unwrap();
        fs::write(
            dirs.config.join("settings.json"),
            br#"{"unrelated":"retained"}"#,
        )
        .unwrap();
        let secrets_before = fs::read(dirs.config.join("secrets.json")).unwrap();
        let settings_before = fs::read(dirs.config.join("settings.json")).unwrap();
        let control = DesktopControl::load(&dirs);
        let snapshot = control.snapshot();
        assert_eq!(snapshot.policy, policy(false, 1.0));
        assert_eq!(snapshot.error, None);
        assert!(!snapshot.failure_latched);
        assert_eq!(
            fs::read(dirs.config.join("secrets.json")).unwrap(),
            secrets_before
        );
        assert_eq!(
            fs::read(dirs.config.join("settings.json")).unwrap(),
            settings_before
        );
        assert_eq!(
            crate::secrets::load_jev_key(&dirs)
                .unwrap()
                .unwrap()
                .expose(),
            key.expose()
        );
        let status = super::super::desktop_status(&control, &dirs);
        assert_eq!(
            status.state,
            super::super::JevState::Disabled {
                reason: super::super::Disabled::UserDisabled,
            }
        );
        assert_eq!(status.usage.as_ref().unwrap().budget_usd, 1.0);
        assert!(
            !format!("{snapshot:?} {}", serde_json::to_string(&status).unwrap())
                .contains(key.expose())
        );
        // Host projection only: actual GUI/API startup injection is tested by consumers.
        assert!(!dirs.config.join("jev-policy.json").exists());
        // A secrets path that cannot be read as a file must also be irrelevant.
        fs::remove_file(dirs.config.join("secrets.json")).unwrap();
        fs::create_dir(dirs.config.join("secrets.json")).unwrap();
        assert_eq!(DesktopControl::load(&dirs).snapshot(), snapshot);
    }

    #[test]
    fn desktop_default_off_valid_objects_default_only_missing_fields() {
        for (json, expected) in [
            ("{}", policy(false, 1.0)),
            (r#"{"enabled":false}"#, policy(false, 1.0)),
            (r#"{"enabled":true}"#, policy(true, 1.0)),
            (r#"{"monthlyBudgetUsd":0.04}"#, policy(false, 0.04)),
            (
                r#"{"enabled":true,"monthlyBudgetUsd":0}"#,
                policy(true, 0.0),
            ),
        ] {
            let (_root, dirs) = fixture();
            fs::write(dirs.config.join("jev-policy.json"), json).unwrap();
            let state = DesktopControl::load(&dirs).snapshot();
            assert_eq!(state.policy, expected, "{json}");
            assert_eq!(state.error, None);
        }
    }

    #[test]
    // spectra-scenario: jev-settings / Corrupt policy is not a default allowance
    fn desktop_default_off_corrupt_policy_is_zero_and_nonsecret() {
        for json in [
            "{",
            "null",
            "[]",
            "false",
            "42",
            r#""fake-key""#,
            r#"{"enabled":"fake-key"}"#,
            r#"{"enabled":null}"#,
            r#"{"monthlyBudgetUsd":null}"#,
            r#"{"monthlyBudgetUsd":"0.04"}"#,
            r#"{"monthlyBudgetUsd":true}"#,
            r#"{"monthlyBudgetUsd":-1}"#,
            r#"{"monthlyBudgetUsd":1e999}"#,
            r#"{"monthlyBudgetUsd":NaN}"#,
            r#"{"fake-key":"fake-key"}"#,
        ] {
            let (_root, dirs) = fixture();
            fs::write(dirs.config.join("jev-policy.json"), json).unwrap();
            let state = DesktopControl::load(&dirs).snapshot();
            assert_eq!(state.policy, policy(false, 0.0), "{json}");
            assert!(state.failure_latched);
            let error = state.error.expect("corruption must report an error");
            assert!(!format!("{error} {error:?} {state:?}").contains("fake-key"));
            assert_eq!(
                fs::read_to_string(dirs.config.join("jev-policy.json")).unwrap(),
                json
            );
        }
    }

    #[test]
    fn desktop_default_off_read_error_latches_until_policy_save() {
        let (_root, dirs) = fixture();
        let path = dirs.config.join("jev-policy.json");
        fs::create_dir(&path).unwrap();
        let control = DesktopControl::load(&dirs);
        assert_eq!(control.snapshot().policy, policy(false, 0.0));
        assert!(control.snapshot().error.is_some());
        control.mutate_key(|| Ok(())).unwrap();
        assert!(control.snapshot().failure_latched);
        assert_eq!(control.snapshot().policy, policy(false, 0.0));
        fs::remove_dir(path).unwrap();
        control.save_policy(policy(true, 0.04)).unwrap();
        assert_eq!(control.snapshot().policy, policy(true, 0.04));
        assert!(!control.snapshot().failure_latched);
        assert_eq!(control.snapshot().error, None);
    }

    #[cfg(unix)]
    #[test]
    fn desktop_policy_file_is_owner_only() {
        use std::os::unix::fs::PermissionsExt;
        let (_root, dirs) = fixture();
        DesktopControl::load(&dirs)
            .save_policy(policy(true, 0.04))
            .unwrap();
        let mode = fs::metadata(dirs.config.join("jev-policy.json"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(
            mode & 0o777,
            0o600,
            "consent policy must not depend on a permissive umask"
        );
    }

    #[test]
    // spectra-scenario: jev-settings / Budget validation and restart
    fn desktop_policy_roundtrip_preserves_generic_staging_and_other_files() {
        let (_root, dirs) = fixture();
        let staging = format!("settings.json.{}.part", std::process::id());
        for name in ["settings.json", "secrets.json", staging.as_str()] {
            fs::write(dirs.config.join(name), b"unrelated sentinel fake-key").unwrap();
        }
        let control = DesktopControl::load(&dirs);
        for budget in [0.04, 0.0] {
            control.save_policy(policy(true, budget)).unwrap();
            let value: serde_json::Value =
                serde_json::from_slice(&fs::read(dirs.config.join("jev-policy.json")).unwrap())
                    .unwrap();
            assert_eq!(
                value,
                serde_json::json!({"enabled": true, "monthlyBudgetUsd": budget})
            );
            assert_eq!(
                DesktopControl::load(&dirs).snapshot().policy,
                policy(true, budget)
            );
        }
        for name in ["settings.json", "secrets.json", staging.as_str()] {
            assert_eq!(
                fs::read(dirs.config.join(name)).unwrap(),
                b"unrelated sentinel fake-key"
            );
        }
    }

    #[test]
    // spectra-scenario: jev-settings / Budget validation and restart
    fn desktop_invalid_budget_edit_preserves_saved_zero() {
        let (_root, dirs) = fixture();
        fs::write(
            dirs.config.join("jev-policy.json"),
            br#"{"enabled":true,"monthlyBudgetUsd":0}"#,
        )
        .unwrap();
        let control = DesktopControl::load(&dirs);
        let before = fs::read(dirs.config.join("jev-policy.json")).unwrap();
        for budget in [-1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            assert!(control.save_policy(policy(true, budget)).is_err());
            assert_eq!(
                fs::read(dirs.config.join("jev-policy.json")).unwrap(),
                before
            );
            assert_eq!(
                DesktopControl::load(&dirs).snapshot().policy,
                policy(true, 0.0)
            );
        }
    }

    #[test]
    fn desktop_key_failure_latches_key_success_cannot_unlock_restart_can() {
        let (_root, dirs) = fixture();
        let control = seeded(&dirs);
        let generation = control.snapshot().generation;
        assert_eq!(
            control.mutate_key(|| Err(DesktopError::KeyWrite)),
            Err(DesktopError::KeyWrite)
        );
        let failed = control.snapshot();
        assert_eq!(failed.generation, generation + 1);
        assert!(!failed.policy.enabled);
        assert!(failed.failure_latched);
        assert!(failed.error.unwrap().to_string().contains("Restart"));
        control.mutate_key(|| Ok(())).unwrap();
        assert!(control.snapshot().failure_latched);
        assert!(control.snapshot().error.is_some());
        assert!(!control.snapshot().mutation_pending);
        assert!(!control.snapshot().policy.enabled);
        assert_eq!(
            DesktopControl::load(&dirs).snapshot().policy,
            policy(true, 0.04)
        );
        control.save_policy(policy(true, 0.0)).unwrap();
        assert!(!control.snapshot().failure_latched);
        assert_eq!(control.snapshot().policy, policy(true, 0.0));
    }

    #[test]
    fn desktop_policy_write_failure_reports_and_requires_explicit_recovery() {
        let (_root, dirs) = fixture();
        let control = seeded(&dirs);
        let path = dirs.config.join("jev-policy.json");
        fs::remove_file(&path).unwrap();
        fs::create_dir(&path).unwrap();
        let generation = control.snapshot().generation;
        assert!(control.save_policy(policy(true, 0.0)).is_err());
        assert_eq!(control.snapshot().generation, generation + 1);
        assert!(!control.snapshot().mutation_pending);
        assert!(control.snapshot().failure_latched);
        assert!(!control.snapshot().policy.enabled);
        assert!(control.snapshot().error.is_some());
        control.mutate_key(|| Ok(())).unwrap();
        assert!(control.snapshot().failure_latched);
        fs::remove_dir(&path).unwrap();
        control.save_policy(policy(true, 0.04)).unwrap();
        assert_eq!(control.snapshot().policy, policy(true, 0.04));
        assert!(!control.snapshot().failure_latched);
    }

    #[test]
    fn desktop_key_save_only_writes_secrets_not_unsaved_policy() {
        let (_root, dirs) = fixture();
        let control = seeded(&dirs);
        let before = fs::read(dirs.config.join("jev-policy.json")).unwrap();
        fs::write(dirs.config.join("settings.json"), b"settings sentinel").unwrap();
        let _unsaved_draft = policy(false, 99.0);
        control
            .mutate_key(|| {
                fs::write(dirs.config.join("secrets.json"), b"fake-key-B")
                    .map_err(|_| DesktopError::KeyWrite)
            })
            .unwrap();
        assert_eq!(
            fs::read(dirs.config.join("secrets.json")).unwrap(),
            b"fake-key-B"
        );
        assert_eq!(
            fs::read(dirs.config.join("jev-policy.json")).unwrap(),
            before
        );
        assert_eq!(
            fs::read(dirs.config.join("settings.json")).unwrap(),
            b"settings sentinel"
        );
        assert_eq!(control.snapshot().policy, policy(true, 0.04));
        assert_eq!(control.snapshot().generation, 1);
    }

    #[test]
    fn desktop_duplicate_policy_fields_are_rejected() {
        let (_root, dirs) = fixture();
        fs::write(
            dirs.config.join("jev-policy.json"),
            br#"{"enabled":true,"enabled":false}"#,
        )
        .unwrap();
        let state = DesktopControl::load(&dirs).snapshot();
        assert_eq!(state.policy, policy(false, 0.0));
        assert_eq!(state.error, Some(DesktopError::InvalidPolicy));
        assert!(state.failure_latched);
    }

    #[test]
    fn desktop_invalid_edit_leaves_effective_state_unchanged() {
        let (_root, dirs) = fixture();
        let control = seeded(&dirs);
        let before = control.snapshot();
        for budget in [-1.0, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
            let error = control.save_policy(policy(false, budget)).unwrap_err();
            assert_eq!(error, DesktopError::InvalidBudget);
            assert!(!error.to_string().contains("process is disabled"));
            assert_eq!(control.snapshot(), before);
        }
    }

    #[test]
    fn desktop_key_panic_latches_and_allows_explicit_recovery() {
        let (_root, dirs) = fixture();
        let control = seeded(&dirs);
        let before = control.snapshot().generation;
        let panic = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _ = control.mutate_key(|| panic!("synthetic callback failure"));
        }));
        assert!(panic.is_err());
        let state = control.snapshot();
        assert_eq!(state.generation, before + 1);
        assert!(!state.policy.enabled);
        assert!(!state.mutation_pending);
        assert!(state.failure_latched);
        assert_eq!(state.error, Some(DesktopError::KeyWrite));
        control.mutate_key(|| Ok(())).unwrap();
        assert!(control.snapshot().failure_latched);
        control.save_policy(policy(true, 0.04)).unwrap();
        assert_eq!(control.snapshot().policy, policy(true, 0.04));
        assert!(!control.snapshot().failure_latched);
    }

    #[test]
    fn desktop_generation_exhaustion_never_wraps_or_runs_callback() {
        let (_root, dirs) = fixture();
        let control = seeded(&dirs);
        control.state().generation = u64::MAX;
        let mut called = false;
        assert_eq!(
            control.mutate_key(|| {
                called = true;
                Ok(())
            }),
            Err(DesktopError::GenerationExhausted)
        );
        assert!(!called);
        assert_eq!(control.snapshot().generation, u64::MAX);
        assert!(control.snapshot().failure_latched);
        assert!(!control.snapshot().policy.enabled);
        assert_eq!(
            control.save_policy(policy(true, 1.0)),
            Err(DesktopError::GenerationExhausted)
        );
    }

    #[test]
    fn desktop_pending_io_keeps_snapshot_responsive_and_serializes_mutations() {
        let (_root, dirs) = fixture();
        let control = Arc::new(seeded(&dirs));
        let initial = control.snapshot().generation;
        let (entered_tx, entered_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        let first = Arc::clone(&control);
        let worker = std::thread::spawn(move || {
            first.mutate_key(|| {
                entered_tx.send(()).unwrap();
                release_rx
                    .recv_timeout(Duration::from_secs(5))
                    .map_err(|_| DesktopError::KeyWrite)
            })
        });
        entered_rx
            .recv_timeout(Duration::from_secs(2))
            .expect("production hook must execute");
        let (snapshot_tx, snapshot_rx) = mpsc::channel();
        let reader = Arc::clone(&control);
        let reader_thread =
            std::thread::spawn(move || snapshot_tx.send(reader.snapshot()).unwrap());
        let pending = snapshot_rx
            .recv_timeout(Duration::from_secs(2))
            .expect("snapshot must not wait for disk I/O");
        assert_eq!(pending.generation, initial + 1);
        assert!(pending.mutation_pending);
        assert!(!pending.policy.enabled);
        let (started_tx, started_rx) = mpsc::channel();
        let (second_tx, second_rx) = mpsc::channel();
        let second = Arc::clone(&control);
        let second_worker = std::thread::spawn(move || {
            started_tx.send(()).unwrap();
            let result = second.save_policy(policy(true, 0.0));
            second_tx.send(result).unwrap();
        });
        started_rx.recv_timeout(Duration::from_secs(2)).unwrap();
        assert!(
            matches!(
                second_rx.recv_timeout(Duration::from_millis(100)),
                Err(mpsc::RecvTimeoutError::Timeout)
            ),
            "policy save must serialize behind pending key I/O"
        );
        release_tx.send(()).unwrap();
        worker.join().unwrap().unwrap();
        second_rx
            .recv_timeout(Duration::from_secs(2))
            .unwrap()
            .unwrap();
        second_worker.join().unwrap();
        reader_thread.join().unwrap();
        assert_eq!(control.snapshot().generation, initial + 2);
        assert_eq!(control.snapshot().policy, policy(true, 0.0));
        assert!(!control.snapshot().mutation_pending);
    }
}
