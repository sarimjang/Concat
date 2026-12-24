// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

use super::*;
use concat_host::{dirs::AppDirs, jev::desktop::DesktopPolicy};
use std::{
    path::PathBuf,
    sync::atomic::{AtomicU64, Ordering},
};

const Q: &str = "馬賽克";
static NEXT: AtomicU64 = AtomicU64::new(0);

// No Slint initialization, native Studio services, HOME or real credentials.
struct Fixture {
    root: PathBuf,
    control: Arc<DesktopControl>,
}
impl Fixture {
    fn new(enabled: bool) -> Self {
        let root = std::env::temp_dir().join(format!(
            "concat-shelf-red-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&root).unwrap();
        let control = Arc::new(DesktopControl::load(&AppDirs::under(&root)));
        if enabled {
            control.save_policy(policy(true, 1.0)).unwrap();
        }
        Self { root, control }
    }
    fn state(&self) -> State {
        State::new(Arc::clone(&self.control))
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}
fn policy(enabled: bool, budget: f64) -> DesktopPolicy {
    DesktopPolicy {
        enabled,
        monthly_budget_usd: budget,
    }
}
fn ranking(id: &str) -> Ranking {
    Ranking {
        model: "jev-1.14.0".into(),
        ranked: vec![(id.into(), 0.99)],
        no_match: 0.01,
    }
}
fn start(state: &mut State, query: &str) -> Request {
    let pause = state
        .edited(Kind::Effect, query, false)
        .expect("enabled edit grants intent");
    let mut requests = state.ready(pause);
    assert_eq!(
        requests.len(),
        1,
        "one eligible edit must start exactly one request"
    );
    requests.pop().unwrap()
}
fn seed(state: &mut State) {
    let request = start(state, Q);
    assert!(state.complete(&request, Ok(ranking("concat.pixelate"))));
    assert!(state.ranking(Kind::Effect, Q).is_some());
}

#[test]
fn desktop_default_off_has_no_gui_intent_or_ranking() {
    let fixture = Fixture::new(false);
    let mut state = fixture.state();
    assert!(
        !state.version().enabled,
        "shelf stamp must carry effective permission"
    );
    assert!(state.edited(Kind::Effect, Q, false).is_none());
    assert!(state.ranking(Kind::Effect, Q).is_none());
}

#[test]
fn desktop_cache_invalidation_held_ranking_hidden_without_query_or_publish() {
    for mutation in 0..4 {
        let fixture = Fixture::new(true);
        let mut state = fixture.state();
        seed(&mut state);
        let before = state.version();
        match mutation {
            0 => fixture.control.save_policy(policy(false, 1.0)).unwrap(),
            1 | 2 => fixture.control.mutate_key(|| Ok(())).unwrap(), // replace / clear
            _ => fixture.control.save_policy(policy(true, 0.04)).unwrap(),
        }
        // In particular no edited(), ready() or explicit sync before this read.
        assert!(
            state.ranking(Kind::Effect, Q).is_none(),
            "mutation {mutation}: stale ranking leaked"
        );
        assert_ne!(
            before,
            state.version(),
            "mutation must invalidate shelf stamp"
        );
        assert_eq!(
            state.version().generation,
            fixture.control.snapshot().generation
        );
        assert_eq!(
            state.version().enabled,
            fixture.control.snapshot().policy.enabled
        );
    }
}

#[test]
fn desktop_stamp_distinguishes_pending_and_completed_same_generation() {
    let fixture = Fixture::new(true);
    let state = fixture.state();
    let before = state.version();
    let mut pending = before;
    fixture
        .control
        .mutate_key(|| {
            pending = state.version();
            assert!(!pending.enabled);
            assert_ne!(pending, before);
            Ok(())
        })
        .unwrap();
    let after = state.version();
    assert_eq!(after.generation, pending.generation);
    assert!(after.enabled);
    assert_ne!(
        after, pending,
        "effective flag changes without a second generation increment"
    );
}

#[test]
fn desktop_old_completion_cannot_publish_or_remove_new_same_query() {
    let fixture = Fixture::new(true);
    let mut state = fixture.state();
    let old = start(&mut state, Q);
    fixture.control.mutate_key(|| Ok(())).unwrap();
    let new = start(&mut state, Q);
    assert_ne!(old.capture.generation(), new.capture.generation());
    let before = state.version();
    assert!(!state.complete(&old, Ok(ranking("obsolete"))));
    assert_eq!(
        state.version(),
        before,
        "stale completion must not trigger publication"
    );
    assert!(state.ranking(Kind::Effect, Q).is_none());
    assert!(state.complete(&new, Ok(ranking("replacement"))));
    let after = state.version();
    assert!(!state.complete(&old, Err(Unavailable::Busy)));
    assert_eq!(state.version(), after);
    assert_eq!(
        state.ranking(Kind::Effect, Q).unwrap().picks(),
        vec!["replacement"]
    );
}

#[test]
fn desktop_disabled_then_enabled_does_not_replay_old_text() {
    let fixture = Fixture::new(true);
    let mut state = fixture.state();
    let old_pause = state.edited(Kind::Effect, Q, false).unwrap();
    fixture.control.save_policy(policy(false, 1.0)).unwrap();
    fixture.control.save_policy(policy(true, 1.0)).unwrap();
    assert!(state.ready(old_pause).is_empty(), "enabling is not an edit");
    assert_eq!(
        start(&mut state, "馬賽克效果").capture.generation(),
        fixture.control.snapshot().generation
    );
}

#[test]
fn desktop_edit_during_mutation_does_not_grant_intent_after_completion() {
    let fixture = Fixture::new(true);
    let mut state = fixture.state();
    let old_pause = state.edited(Kind::Effect, Q, false).unwrap();
    let mut during = None;
    fixture
        .control
        .mutate_key(|| {
            during = state.edited(Kind::Effect, "馬賽克效果", false);
            Ok(())
        })
        .unwrap();
    assert!(
        during.is_none(),
        "mutation-time edits cannot confer future permission"
    );
    assert!(state.ready(old_pause).is_empty());
    start(&mut state, "馬賽克效果新");
}

#[test]
fn desktop_publish_tab_enter_without_edit_never_grants_intent_in_any_tab() {
    for mutation in 0..4 {
        let fixture = Fixture::new(true);
        let mut state = fixture.state();
        let mut pauses = Vec::new();
        for kind in [Kind::Filter, Kind::Effect, Kind::Audio, Kind::Transition] {
            pauses.push(state.edited(kind, Q, false).unwrap());
        }
        match mutation {
            0 => {
                fixture.control.save_policy(policy(false, 1.0)).unwrap();
                fixture.control.save_policy(policy(true, 1.0)).unwrap();
            }
            1 | 2 => fixture.control.mutate_key(|| Ok(())).unwrap(),
            _ => fixture.control.save_policy(policy(true, 0.04)).unwrap(),
        }
        // These read paths model publication/tab selection/Enter: none calls edited.
        for kind in [Kind::Filter, Kind::Effect, Kind::Audio, Kind::Transition] {
            assert!(state.ranking(kind, Q).is_none());
            let _ = state.version();
        }
        for pause in pauses {
            assert!(
                state.ready(pause).is_empty(),
                "mutation {mutation}: an old tab intent survived"
            );
        }
        let pause = state.edited(Kind::Effect, "馬賽克效果", false).unwrap();
        let requests = state.ready(pause);
        assert_eq!(
            requests.len(),
            1,
            "fresh edit must not replay the other three tabs"
        );
        assert_eq!(requests[0].key.kind, Some(Kind::Effect));
    }
}

#[test]
fn desktop_stale_debounce_cannot_send_fresh_intent_early() {
    let fixture = Fixture::new(true);
    let mut state = fixture.state();
    let old = state.edited(Kind::Effect, Q, false).unwrap();
    fixture.control.mutate_key(|| Ok(())).unwrap();
    let fresh = state.edited(Kind::Effect, "馬賽克效果", false).unwrap();
    assert_ne!(old, fresh);
    assert!(
        state.ready(old).is_empty(),
        "already queued timer must not steal new edit's 400ms pause"
    );
    assert_eq!(state.ready(fresh).len(), 1);
}

#[test]
fn desktop_stale_debounce_without_mutation_is_also_rejected() {
    let fixture = Fixture::new(true);
    let mut state = fixture.state();
    let first = state.edited(Kind::Effect, Q, false).unwrap();
    let last = state.edited(Kind::Effect, "馬賽克效果", false).unwrap();
    assert!(state.ready(first).is_empty());
    assert_eq!(state.ready(last).len(), 1);
}

#[test]
fn desktop_four_gui_slots_survive_generations_and_publication() {
    let fixture = Fixture::new(true);
    let mut state = fixture.state();
    let mut held = Vec::new();
    for n in 0..4 {
        held.push(start(&mut state, &format!("馬賽克{n}")));
        fixture.control.mutate_key(|| Ok(())).unwrap();
    }
    let capture = fixture.control.capture().unwrap();
    assert!(matches!(
        capture.reserve_search(SearchConsumer::Gui),
        Err(Unavailable::Busy)
    ));
    let pause = state.edited(Kind::Effect, "新查詢", false).unwrap();
    assert!(state.ready(pause).is_empty());
    let old = held.remove(0);
    assert!(!state.complete(&old, Ok(ranking("old"))));
    assert!(
        matches!(
            capture.reserve_search(SearchConsumer::Gui),
            Err(Unavailable::Busy)
        ),
        "publication still owns work"
    );
    drop(old);
    let request = start(&mut state, "最新查詢");
    assert_eq!(request.capture.generation(), capture.generation());
    assert!(matches!(
        capture.reserve_search(SearchConsumer::Gui),
        Err(Unavailable::Busy)
    ));
    drop(request);
    assert!(capture.reserve_search(SearchConsumer::Gui).is_ok());
}

#[test]
fn desktop_shared_control_invalidates_gui_and_api_capture_without_resetting_pools() {
    let fixture = Fixture::new(true);
    let mut gui = fixture.state();
    seed(&mut gui);
    let api_capture = fixture.control.capture().unwrap();
    let api_work: Vec<_> = (0..4)
        .map(|_| api_capture.reserve_search(SearchConsumer::Api).unwrap())
        .collect();
    let gui_request = start(&mut gui, "音訊效果");
    fixture.control.save_policy(policy(true, 0.04)).unwrap();
    assert!(api_capture.ensure_current().is_err());
    assert!(gui.ranking(Kind::Effect, Q).is_none());
    assert!(!gui.complete(&gui_request, Ok(ranking("old"))));
    let fresh = fixture.control.capture().unwrap();
    assert!(matches!(
        fresh.reserve_search(SearchConsumer::Api),
        Err(Unavailable::Busy)
    ));
    assert!(
        fresh.reserve_search(SearchConsumer::Gui).is_ok(),
        "API and GUI pools stay independent"
    );
    drop(api_work);
    assert!(fresh.reserve_search(SearchConsumer::Api).is_ok());
}

#[test]
fn desktop_favourites_empty_and_substring_search_remain_local() {
    let fixture = Fixture::new(true);
    let mut state = fixture.state();
    for (query, favourites) in [(Q, true), ("", false), ("   ", false)] {
        if let Some(pause) = state.edited(Kind::Effect, query, favourites) {
            assert!(state.ready(pause).is_empty());
        }
    }
    assert!(search::substring("pixel", "Pixelate", ""));
    assert_eq!(super::super::PAUSE, std::time::Duration::from_millis(400));
}

#[test]
fn desktop_view_cleared_or_favourited_before_debounce_cancels_without_intent() {
    for (text, favourites) in [("", false), (Q, true), ("different text", false)] {
        let fixture = Fixture::new(true);
        let mut state = fixture.state();
        let pause = state.edited(Kind::Effect, Q, false).unwrap();
        state.view(Kind::Effect, text, favourites);
        assert!(state.ready(pause).is_empty());
        // Restoring text by navigation is still not an edit.
        state.view(Kind::Effect, Q, false);
        assert!(state.ready(pause).is_empty());
        start(&mut state, "新馬賽克");
    }
}

#[test]
fn desktop_failed_attempt_is_not_retried_by_another_tabs_edit() {
    let fixture = Fixture::new(true);
    let mut state = fixture.state();
    let request = start(&mut state, Q);
    assert!(!state.complete(&request, Err(Unavailable::Busy)));
    drop(request);
    let pause = state.edited(Kind::Audio, "音樂", false).unwrap();
    let requests = state.ready(pause);
    assert_eq!(requests.len(), 1);
    assert_eq!(requests[0].key.kind, Some(Kind::Audio));
}

#[test]
fn desktop_held_ranking_is_hidden_while_mutation_io_is_pending() {
    let fixture = Fixture::new(true);
    let mut state = fixture.state();
    seed(&mut state);
    fixture
        .control
        .mutate_key(|| {
            assert!(state.ranking(Kind::Effect, Q).is_none());
            assert!(!state.version().enabled);
            Ok(())
        })
        .unwrap();
    assert!(state.ranking(Kind::Effect, Q).is_none());
}

#[test]
fn desktop_current_ranking_changes_stamp_and_is_only_requested_once() {
    let fixture = Fixture::new(true);
    let mut state = fixture.state();
    let pause = state.edited(Kind::Effect, Q, false).unwrap();
    let mut requests = state.ready(pause);
    assert_eq!(requests.len(), 1);
    let request = requests.pop().unwrap();
    assert!(state.ready(pause).is_empty());
    let before = state.version();
    assert!(state.complete(&request, Ok(ranking("concat.pixelate"))));
    assert_ne!(before, state.version());
    assert_eq!(
        state.ranking(Kind::Effect, Q).unwrap().picks(),
        vec!["concat.pixelate"]
    );
    assert!(state.ready(pause).is_empty());
}
