// SPDX-License-Identifier: AGPL-3.0-or-later
//! Explicit check worker boundary. The caller retains DesktopWork through publication.
use super::jev::CheckOutcome;
use concat_host::{
    AppDirs,
    jev::{
        JevClient, JevConfig, KeySource,
        desktop::{DesktopCapture, DesktopWork},
    },
};
use std::panic::{AssertUnwindSafe, catch_unwind};

/// Called only off-thread with the identity/reservation obtained before loading
/// saved credentials. No mutation, budget inspection, or ledger write here.
/// Endpoint overrides retain JevClient's existing loopback-only validation.
pub(super) fn run(
    dirs: &AppDirs,
    capture: DesktopCapture,
    work: &DesktopWork,
    endpoint: Option<&str>,
) -> CheckOutcome {
    run_with_loader(dirs, capture, work, endpoint, || {
        KeySource::Saved.key(dirs).map_err(|_| ())
    })
}

fn run_with_loader(
    dirs: &AppDirs,
    capture: DesktopCapture,
    work: &DesktopWork,
    endpoint: Option<&str>,
    load: impl FnOnce() -> Result<Option<concat_host::secrets::Secret>, ()>,
) -> CheckOutcome {
    if let Err(error) = capture.ensure_current() {
        return CheckOutcome::from_unavailable(error);
    }
    let key = match load() {
        Ok(key) => key,
        Err(_) => return CheckOutcome::KeyUnreadable,
    };
    let mut client = JevClient::new(key, JevConfig::default(), dirs).with_desktop(capture);
    if let Some(endpoint) = endpoint {
        client = match client.with_endpoint(endpoint) {
            Ok(client) => client,
            Err(_) => return CheckOutcome::Rejected,
        };
    }
    match client.check_with_work(work) {
        Ok(_) => CheckOutcome::Success, // Drop model names at the worker boundary.
        Err(error) => CheckOutcome::from_unavailable(error),
    }
}

/// On spawn failure the dropped closure releases its reservation. On panic a
/// fixed result is published, still owning work until the UI bridge drops it.
pub(super) fn dispatch(
    work: DesktopWork,
    execute: impl FnOnce(&DesktopWork) -> CheckOutcome + Send + 'static,
    publish: impl FnOnce(CheckOutcome, DesktopWork) + Send + 'static,
    spawn: impl FnOnce(Box<dyn FnOnce() + Send>) -> Result<(), ()>,
) -> Result<(), ()> {
    spawn(Box::new(move || {
        let outcome =
            catch_unwind(AssertUnwindSafe(|| execute(&work))).unwrap_or(CheckOutcome::WorkerFailed);
        publish(outcome, work);
    }))
}

#[cfg(test)]
#[path = "check_tests.rs"]
mod tests;
