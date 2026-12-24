// SPDX-License-Identifier: AGPL-3.0-or-later
use super::*;
use concat_host::jev::{Spend, UsageSnapshot};

fn fixture() -> (AppDirs, Arc<DesktopControl>, Adapter) {
    static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
    let root = std::env::temp_dir().join(format!(
        "concat-jev-usage-ui-{}-{}",
        std::process::id(),
        NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
    ));
    std::fs::create_dir(&root).unwrap();
    let dirs = AppDirs {
        config: root.clone(),
        data: root,
    };
    let control = Arc::new(DesktopControl::load(&dirs));
    let mut adapter = Adapter::new(&control);
    adapter.state.open(control.snapshot());
    (dirs, control, adapter)
}
#[test]
fn usage_failed_spawn_publishes_unknown_without_io_or_error_overwrite() {
    let (dirs, control, mut adapter) = fixture();
    publish(&mut adapter, &control, known());
    adapter.state.event(
        Event::InputError(Problem::InvalidBudget),
        control.snapshot(),
    );
    let before = control.snapshot();
    let stamp = adapter.state.read_stamp(before).unwrap();
    adapter.read_usage_with(
        &control,
        dirs.clone(),
        stamp,
        before.policy.monthly_budget_usd,
        |job| {
            drop(job);
            Err(())
        },
    );
    let view = adapter.state.view();
    let usage = view.usage.unwrap();
    assert!(usage.spend.is_none());
    assert_eq!(usage.month.len(), 7);
    assert_eq!(&usage.month[4..5], "-");
    assert_eq!(adapter.usage_budget(), "1");
    assert_eq!(view.problem, Some(Problem::InvalidBudget));
    assert_eq!(control.snapshot().policy, before.policy);
    assert_eq!(control.snapshot().generation, before.generation);
    assert_eq!(control.snapshot().failure_latched, before.failure_latched);
    assert_eq!(std::fs::read_dir(&dirs.config).unwrap().count(), 0);
    std::fs::remove_dir_all(dirs.config).unwrap();
}

#[test]
fn usage_worker_panic_delivers_typed_unknown_completion() {
    let stamp = jev::ReadStamp {
        epoch: 3,
        generation: 4,
    };
    let (send, receive) = std::sync::mpsc::channel();
    dispatch_usage(
        stamp,
        || panic!("injected ledger worker panic"),
        move |event| send.send(event).unwrap(),
        |job| {
            job();
            Ok(())
        },
    )
    .unwrap();
    let Event::UsageFinished(actual, usage) = receive.try_recv().unwrap() else {
        panic!("expected typed usage completion");
    };
    assert_eq!(actual, stamp);
    assert!(usage.spend.is_none());
    assert_eq!(usage.month.len(), 7);
    assert_eq!(&usage.month[4..5], "-");
    assert!(receive.try_recv().is_err());
}

fn known() -> UsageSnapshot {
    UsageSnapshot {
        month: "2026-11".into(),
        spend: Some(Spend {
            month: "2026-11".into(),
            input_tokens: 1,
            usd: 0.000000042,
            budget_usd: 99.0,
        }),
    }
}
fn publish(adapter: &mut Adapter, control: &Arc<DesktopControl>, usage: UsageSnapshot) {
    let stamp = adapter.state.read_stamp(control.snapshot()).unwrap();
    adapter
        .state
        .event(Event::UsageFinished(stamp, usage), control.snapshot());
}

#[test]
fn usage_loading_and_pinned_model_are_pure_projections() {
    let (dirs, _, adapter) = fixture();
    assert_eq!(
        adapter.model(),
        concat_host::jev::JevConfig::default().model
    );
    assert_eq!(
        adapter.usage_month(),
        crate::i18n::t("settings.jevUsageLoading")
    );
    assert_eq!(
        adapter.usage_tokens(),
        crate::i18n::t("settings.jevUsageLoading")
    );
    assert_eq!(
        adapter.usage_cost(),
        crate::i18n::t("settings.jevUsageLoading")
    );
    assert_eq!(adapter.usage_budget(), "1");
    assert_eq!(std::fs::read_dir(&dirs.config).unwrap().count(), 0);
    std::fs::remove_dir_all(dirs.config).unwrap();
}

#[test]
fn usage_bad_key_does_not_hide_known_usage_or_overwrite_input_error() {
    let (dirs, control, mut adapter) = fixture();
    let stamp = adapter.state.read_stamp(control.snapshot()).unwrap();
    adapter.state.event(
        Event::ReadFinished(stamp, Err(Problem::Read)),
        control.snapshot(),
    );
    adapter.state.event(
        Event::InputError(Problem::InvalidBudget),
        control.snapshot(),
    );
    publish(&mut adapter, &control, known());
    let view = adapter.state.view();
    assert_eq!(view.usage, Some(known()));
    assert_eq!(view.presence, Presence::Unknown);
    assert_eq!(view.problem, Some(Problem::InvalidBudget));
    assert_eq!(adapter.usage_month(), "2026-11");
    assert_eq!(adapter.usage_tokens(), "1");
    assert_eq!(adapter.usage_cost().parse::<f64>().unwrap(), 0.000000042);
    // Ignore the captured spend budget and an unsaved editor draft.
    adapter.state.edit_budget(123.0).unwrap();
    assert_eq!(adapter.usage_budget(), "1");
    std::fs::remove_dir_all(dirs.config).unwrap();
}

#[test]
fn usage_unknown_keeps_month_budget_and_existing_error() {
    let (dirs, control, mut adapter) = fixture();
    adapter
        .state
        .event(Event::InputError(Problem::KeyWrite), control.snapshot());
    let usage = UsageSnapshot {
        month: "2026-11".into(),
        spend: None,
    };
    publish(&mut adapter, &control, usage.clone());
    assert_eq!(adapter.state.view().usage, Some(usage));
    assert_eq!(adapter.state.view().problem, Some(Problem::KeyWrite));
    assert_eq!(adapter.usage_month(), "2026-11");
    assert_eq!(
        adapter.usage_tokens(),
        crate::i18n::t("settings.jevUsageUnknown")
    );
    assert_eq!(
        adapter.usage_cost(),
        crate::i18n::t("settings.jevUsageUnknown")
    );
    assert_eq!(adapter.usage_budget(), "1");
    std::fs::remove_dir_all(dirs.config).unwrap();
}

#[test]
fn usage_stale_completion_after_close_reopen_and_rotation_is_ignored() {
    let (dirs, control, mut adapter) = fixture();
    let old = adapter.state.read_stamp(control.snapshot()).unwrap();
    publish(&mut adapter, &control, known());
    assert_eq!(adapter.state.view().usage, Some(known()));
    adapter.state.close();
    let closed = adapter.state.view();
    adapter.state.event(
        Event::UsageFinished(
            old,
            UsageSnapshot {
                month: "1999-01".into(),
                spend: None,
            },
        ),
        control.snapshot(),
    );
    assert_eq!(adapter.state.view(), closed);
    adapter.state.open(control.snapshot());
    assert!(
        adapter.state.view().usage.is_none(),
        "reopen awaits a new read"
    );
    let reopened = adapter.state.view();
    adapter
        .state
        .event(Event::UsageFinished(old, known()), control.snapshot());
    assert_eq!(adapter.state.view(), reopened);
    let before_rotation = adapter.state.read_stamp(control.snapshot()).unwrap();
    let ticket = control.begin_key().unwrap();
    drop(ticket);
    let before = adapter.state.view();
    adapter.state.event(
        Event::UsageFinished(before_rotation, known()),
        control.snapshot(),
    );
    assert_eq!(adapter.state.view(), before);
    std::fs::remove_dir_all(dirs.config).unwrap();
}

#[test]
fn usage_completion_rejected_while_host_or_local_mutation_pending() {
    let (dirs, control, mut adapter) = fixture();
    publish(&mut adapter, &control, known());
    assert_eq!(adapter.state.view().usage, Some(known()));
    // Host pending guard, with a deliberately current generation stamp.
    let ticket = control.begin_key().unwrap();
    let stamp = jev::ReadStamp {
        epoch: adapter.state.view().epoch,
        generation: control.snapshot().generation,
    };
    let before = adapter.state.view();
    adapter.state.event(
        Event::UsageFinished(
            stamp,
            UsageSnapshot {
                month: "1999-01".into(),
                spend: None,
            },
        ),
        control.snapshot(),
    );
    assert_eq!(adapter.state.view(), before);
    drop(ticket);
    // Local pending survives host completion until its Finished message.
    let (_op, ticket) = adapter.state.begin_enabled(&control, false).unwrap();
    ticket.run().unwrap();
    let stamp = jev::ReadStamp {
        epoch: adapter.state.view().epoch,
        generation: control.snapshot().generation,
    };
    let before = adapter.state.view();
    adapter
        .state
        .event(Event::UsageFinished(stamp, known()), control.snapshot());
    assert_eq!(adapter.state.view(), before);
    std::fs::remove_dir_all(dirs.config).unwrap();
}
