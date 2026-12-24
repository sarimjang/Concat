// SPDX-License-Identifier: AGPL-3.0-or-later
//! Real compiled widget regression, with no native backend or system clipboard.
//! Run only through the parent test: its exact-filter child owns Slint's platform.
use slint::platform::software_renderer::{MinimalSoftwareWindow, RepaintBufferType};
use slint::platform::{
    self, Clipboard, Key, Platform, PlatformError, PointerEventButton, WindowAdapter, WindowEvent,
};
use slint::{ComponentHandle, SharedString};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};

slint::slint! {
    import { JevSettings } from "../../../../ui/dialogs/jev-settings.slint";
    import { Theme } from "../../../../ui/theme/theme.slint";
    export { I18n } from "../../../../ui/i18n.slint";
    export component SecretHarness inherits Window {
        width: 600px;
        height: root.render-height;
        background: black;
        in property <length> render-height: 900px;
        in property <bool> evidence;
        in property <bool> active;
        in property <bool> restart;
        in property <bool> check-enabled: true;
        in property <string> status;
        in property <string> check-status;
        in property <string> model;
        in property <string> usage-month;
        in property <string> usage-tokens;
        in property <string> usage-cost;
        in property <string> usage-budget;
        in property <string> budget: "12";
        in property <string> presence: "Present";
        out property <int> heartbeats: 0;
        Timer {
            running: root.evidence;
            interval: 10ms;
            triggered => { root.heartbeats += 1; }
        }
        in property <bool> opened;
        in property <bool> busy;
        in property <bool> check-draft;
        out property <int> checks: 0;
        in property <int> reset;
        out property <length> content-height: settings.preferred-height;
        out property <color> field-color: Theme.field;
        callback saved(string);
        callback cleared();
        callback draft(bool);
        // Clipboard plumbing positive control, outside the settings layout.
        // No callbacks or bindings connect this ordinary input to JevSettings.
        TextInput {
            visible: !root.evidence;
            x: 30px;
            y: 850px;
            width: 540px;
            height: 30px;
            single-line: true;
            color: white;
        }
        settings := JevSettings {
            width: parent.width;
            height: self.preferred-height;
            opened: root.opened;
            busy: root.busy;
            check-enabled: root.check-enabled;
            check-draft: root.check-draft;
            active: root.active;
            restart: root.restart;
            status: root.status;
            check-status: root.check-status;
            model: root.model;
            usage-month: root.usage-month;
            usage-tokens: root.usage-tokens;
            usage-cost: root.usage-cost;
            usage-budget: root.usage-budget;
            check => { root.checks += 1; }
            reset: root.reset;
            budget: root.budget;
            // Only presence metadata enters the real component; there is no
            // stored-key property, fixture secret, or secret-valued input binding.
            presence: root.presence;
            key-save(text) => { root.saved(text); }
            key-clear => { root.cleared(); }
            draft-present(value) => { root.draft(value); }
        }
    }
}

const SENTINEL: &str = "in-memory clipboard sentinel (not the OS clipboard)";
fn shortcut_modifier() -> Key {
    // WindowEvent uses Slint's normalized modifiers, not physical OS keys.
    // Slint 1.18.1's winitwindowadapter.rs maps macOS Command/Super to
    // Control before dispatch; core input.rs::shortcut() recognizes Undo
    // and SelectAll through modifiers.control on every native platform.
    Key::Control
}
#[derive(Default)]
struct Memory {
    time: Cell<u64>,
    clipboard: RefCell<String>,
    reads: Cell<usize>,
    writes: Cell<usize>,
}
struct IsolatedPlatform {
    window: Rc<MinimalSoftwareWindow>,
    memory: Rc<Memory>,
}
impl Platform for IsolatedPlatform {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        Ok(self.window.clone())
    }
    fn duration_since_start(&self) -> Duration {
        Duration::from_millis(self.memory.time.get())
    }
    fn clipboard_text(&self, _: Clipboard) -> Option<String> {
        self.memory.reads.set(self.memory.reads.get() + 1);
        Some(self.memory.clipboard.borrow().clone())
    }
    fn set_clipboard_text(&self, text: &str, _: Clipboard) {
        self.memory.writes.set(self.memory.writes.get() + 1);
        *self.memory.clipboard.borrow_mut() = text.into();
    }
    // No event-loop proxy, event loop, native window, or OS clipboard delegation.
}
struct Rig {
    ui: SecretHarness,
    window: Rc<MinimalSoftwareWindow>,
    memory: Rc<Memory>,
    saved: Rc<RefCell<Vec<String>>>,
    draft: Rc<Cell<bool>>,
}
impl Rig {
    fn new() -> Self {
        let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
        let memory = Rc::new(Memory::default());
        *memory.clipboard.borrow_mut() = SENTINEL.into();
        platform::set_platform(Box::new(IsolatedPlatform {
            window: window.clone(),
            memory: memory.clone(),
        }))
        .expect("install isolated platform before constructing any Slint component");
        let ui = SecretHarness::new().unwrap();
        let saved = Rc::new(RefCell::new(Vec::new()));
        let draft = Rc::new(Cell::new(false));
        ui.on_saved({
            let saved = saved.clone();
            move |s| saved.borrow_mut().push(s.to_string())
        });
        ui.on_draft({
            let draft = draft.clone();
            move |v| draft.set(v)
        });
        window.set_size(slint::PhysicalSize::new(600, 900));
        ui.show().unwrap(); // MinimalSoftwareWindow only; does not open a native window.
        window.dispatch_event(WindowEvent::WindowActiveChanged(true));
        let rig = Self {
            ui,
            window,
            memory,
            saved,
            draft,
        };
        rig.ui.set_opened(true);
        rig.settle();
        rig
    }
    fn frame(&self) -> slint::SharedPixelBuffer<slint::Rgb8Pixel> {
        platform::update_timers_and_animations();
        let mut pixels = slint::SharedPixelBuffer::<slint::Rgb8Pixel>::new(
            600,
            self.ui.get_render_height() as u32,
        );
        self.window.request_redraw();
        assert!(self.window.draw_if_needed(|renderer| {
            renderer.render(pixels.make_mut_slice(), 600);
        }));
        pixels
    }
    fn settle(&self) {
        // Evaluate changed handlers/removal first, then expire the real 1ms Timer.
        self.frame();
        self.memory.time.set(self.memory.time.get() + 10);
        self.frame();
        self.frame();
    }
    fn reset(&self) {
        self.ui.set_reset(self.ui.get_reset() + 1);
        self.settle();
    }
    fn click(&self, x: f32, y: f32) {
        // Avoid unintended multi-click selection while probing/focusing.
        self.memory.time.set(self.memory.time.get() + 600);
        platform::update_timers_and_animations();
        let position = slint::LogicalPosition::new(x, y);
        self.window
            .dispatch_event(WindowEvent::PointerMoved { position });
        self.window.dispatch_event(WindowEvent::PointerPressed {
            position,
            button: PointerEventButton::Left,
        });
        self.window.dispatch_event(WindowEvent::PointerReleased {
            position,
            button: PointerEventButton::Left,
        });
        self.frame();
    }
    fn key(&self, text: impl Into<SharedString>) {
        let text = text.into();
        self.window
            .dispatch_event(WindowEvent::KeyPressed { text: text.clone() });
        self.window
            .dispatch_event(WindowEvent::KeyReleased { text });
        self.frame();
    }
    fn chord(&self, modifier: Key, key: impl Into<SharedString>) {
        let modifier: SharedString = modifier.into();
        self.window.dispatch_event(WindowEvent::KeyPressed {
            text: modifier.clone(),
        });
        self.key(key);
        self.window
            .dispatch_event(WindowEvent::KeyReleased { text: modifier });
    }
    fn input_top(&self) -> f32 {
        // Derive geometry from the real rendered field, not font-dependent header
        // heights. JevSettings padding=16, DialogSection inset=14: left=30.
        // x=36 is past the 4px rounded corner but before input's 8px inset.
        // SecureDraft's field is uniquely 34px high (budget Field is 28px).
        let pixels = self.frame();
        let color = self.ui.get_field_color();
        let matches = |y: usize| {
            let p = pixels.as_slice()[y * 600 + 36];
            p.r == color.red() && p.g == color.green() && p.b == color.blue()
        };
        let mut runs = Vec::new();
        let mut y = 0;
        while y < 900 {
            if !matches(y) {
                y += 1;
                continue;
            }
            let start = y;
            while y < 900 && matches(y) {
                y += 1;
            }
            if y - start == 34 {
                runs.push(start);
            }
        }
        assert_eq!(
            runs.len(),
            1,
            "expected one rendered 34px secret field; layout changed"
        );
        runs[0] as f32
    }
    fn check_button_y(&self) -> f32 {
        // Check is the only full-width button at x=26: section buttons begin
        // at x=30. x=26 clears the rounded corner (x=22 clips two rows).
        // Its 28px height has a 1px border, leaving 26 fill rows.
        // Button background animates for 100ms; sample its settled fill.
        self.memory.time.set(self.memory.time.get() + 200);
        let pixels = self.frame();
        let color = self.ui.get_field_color();
        let matches = |y: usize| {
            let p = pixels.as_slice()[y * 600 + 26];
            p.r == color.red() && p.g == color.green() && p.b == color.blue()
        };
        let mut runs = Vec::new();
        let mut y = 0;
        while y < 800 {
            if !matches(y) {
                y += 1;
                continue;
            }
            let start = y;
            while y < 800 && matches(y) {
                y += 1;
            }
            if y - start == 26 {
                runs.push(start);
            }
        }
        assert_eq!(
            runs.len(),
            1,
            "expected one full-width connection-check button"
        );
        runs[0] as f32 + 13.
    }
    fn type_draft(&self, text: &str) -> f32 {
        let top = self.input_top();
        self.click(60., top + 17.);
        self.draft.set(false);
        self.key(text);
        assert!(
            self.draft.get(),
            "pointer must focus the actual password input"
        );
        top
    }
    fn save(&self, top: f32, reveal_extra: f32) {
        // SecureDraft: field 34 + gap 8 + reveal Button 28 + gap 8
        // + optional revealed Text/gap + half of Save Button (14).
        self.click(300., top + 92. + reveal_extra);
        self.settle();
    }
    fn clipboard_untouched(&self) {
        assert_eq!(&*self.memory.clipboard.borrow(), SENTINEL);
        assert_eq!(
            self.memory.writes.get(),
            0,
            "even writing an empty clipboard is forbidden"
        );
        assert_eq!(
            self.memory.reads.get(),
            0,
            "copy/cut must not read a clipboard either"
        );
    }
    fn undo_cannot_restore(&self, replacement: &str) {
        let top = self.input_top();
        self.click(60., top + 17.);
        self.chord(shortcut_modifier(), "z");
        let before = self.saved.borrow().len();
        self.save(top, 0.);
        assert_eq!(
            self.saved.borrow().len(),
            before,
            "Undo revived a submitted/reset/closed draft"
        );
        // Do not select-all: any resurrected bytes would contaminate this payload.
        let top = self.type_draft(replacement);
        self.save(top, 0.);
        assert_eq!(self.saved.borrow().len(), before + 1, "Save click missed");
        assert_eq!(self.saved.borrow().last().unwrap(), replacement);
    }
}

#[test]
// spectra-scenario: jev-settings / Replace without revealing
// spectra-scenario: jev-settings / Clear and close
// spectra-scenario: jev-settings / Damaged storage
// spectra-scenario: jev-settings / Explicit check while off
// spectra-scenario: jev-settings / Unknown usage
// spectra-scenario: jev-settings / Disclosure in both supported test locales
// Composition: composed_private_key_lifecycle + rendered_adapter_evidence;
// readonly_status_and_unknown_usage_emit_no_http_with_positive_observer_control
// observes transport absence. Explicit-check API/ledger assertions also live in
// explicit_check_while_disabled_get_models_has_no_body_or_ledger. The 14 rendered
// captures are visually inspected, not a claim of native-window interaction.
fn real_widget_secret_lifecycle() {
    const CHILD: &str = "CONCAT_JEV_WIDGET_TEST_CHILD";
    if std::env::var_os(CHILD).is_none() {
        // Slint platforms cannot be replaced. Run this exact test alone so other
        // tests cannot initialize a native platform first (nor vice versa).
        let name = concat!(module_path!(), "::real_widget_secret_lifecycle");
        let name = name.split_once("::").unwrap().1; // libtest omits crate name
        let output = std::process::Command::new(std::env::current_exe().unwrap())
            .args(["--exact", name, "--nocapture", "--test-threads=1"])
            .env(CHILD, "1")
            .output()
            .unwrap();
        let stdout = String::from_utf8_lossy(&output.stdout);
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(
            output.status.success(),
            "isolated widget test failed:\n{stdout}\n{stderr}"
        );
        assert!(
            stdout.contains("1 passed;"),
            "exact filter must execute one test:\n{stdout}"
        );
        return;
    }
    let rig = Rig::new();
    assert_eq!(rig.ui.get_checks(), 0, "opening must never trigger a check");
    let check_y = rig.check_button_y();
    let check_offset = check_y - rig.input_top();
    rig.click(300., check_y);
    assert_eq!(
        rig.ui.get_checks(),
        1,
        "explicit check button must dispatch"
    );
    rig.ui.set_check_draft(true);
    rig.settle();
    rig.click(300., rig.input_top() + check_offset);
    assert_eq!(rig.ui.get_checks(), 1, "unsaved draft must block checking");
    rig.ui.set_check_draft(false);
    rig.ui.set_busy(true);
    rig.settle();
    rig.click(300., rig.input_top() + check_offset);
    assert_eq!(
        rig.ui.get_checks(),
        1,
        "pending mutation must block checking"
    );
    rig.ui.set_busy(false);
    rig.settle();
    // Prove that Copy reaches this very platform's in-memory clipboard for an
    // ordinary editable input; password suppression must not pass because the
    // dispatch/clipboard plumbing is dead. Never access the OS clipboard.
    assert!(
        rig.ui.get_content_height() < 850.,
        "clipboard control must not overlap settings"
    );
    rig.click(60., 865.);
    rig.key("fake-normal-copy-control");
    rig.chord(shortcut_modifier(), "a");
    let writes_before_copy = rig.memory.writes.get();
    rig.chord(shortcut_modifier(), "c");
    assert!(
        rig.memory.writes.get() > writes_before_copy,
        "Copy on an ordinary input must call the in-memory platform"
    );
    assert_eq!(
        &*rig.memory.clipboard.borrow(),
        "fake-normal-copy-control",
        "select-all and Copy must capture the entire ordinary input"
    );
    assert!(rig.saved.borrow().is_empty());
    assert!(
        !rig.draft.get(),
        "ordinary control must not emit secret draft callbacks"
    );
    *rig.memory.clipboard.borrow_mut() = SENTINEL.into();
    rig.memory.reads.set(0);
    rig.memory.writes.set(0);
    // Positive controls: a dead shortcut or missed selection must not make the
    // negative security assertions pass vacuously.
    let top = rig.type_draft("fake-undo-control");
    rig.chord(shortcut_modifier(), "z");
    assert!(
        !rig.draft.get(),
        "Undo must edit this same live input back to empty"
    );
    rig.save(top, 0.);
    assert!(rig.saved.borrow().is_empty());
    let top = rig.type_draft("fake-selection-control");
    rig.chord(shortcut_modifier(), "a");
    rig.key("selected-replacement");
    rig.save(top, 0.);
    assert_eq!(
        &*rig.saved.borrow(),
        &["selected-replacement".to_string()],
        "select-all must replace the entire draft"
    );
    // Busy does not discard a separate unsaved key draft, but prevents edits
    // and submission. Re-measure because the budget field becomes plain Text.
    rig.reset();
    rig.type_draft("fake-draft-during-policy-write");
    let before = rig.saved.borrow().len();
    rig.ui.set_busy(true);
    rig.settle();
    let busy_top = rig.input_top();
    rig.click(60., busy_top + 17.);
    rig.key("must-not-be-inserted");
    rig.save(busy_top, 0.);
    assert_eq!(
        rig.saved.borrow().len(),
        before,
        "busy Save must not dispatch"
    );
    rig.ui.set_busy(false);
    rig.settle();
    rig.save(rig.input_top(), 0.);
    assert_eq!(rig.saved.borrow().len(), before + 1);
    assert_eq!(
        rig.saved.borrow().last().unwrap(),
        "fake-draft-during-policy-write"
    );
    for revealed in [false, true] {
        rig.reset();
        let text = if revealed {
            "fake-revealed-draft"
        } else {
            "fake-masked-draft"
        };
        let top = rig.type_draft(text);
        let height = rig.ui.get_content_height();
        let extra = if revealed {
            rig.click(300., top + 56.); // 34 + 8 + half of reveal Button
            let extra = rig.ui.get_content_height() - height;
            assert!(
                extra > 8.,
                "Reveal must actually mount the real nonselectable Text"
            );
            extra
        } else {
            0.
        };
        // Focus/select the editor even while the extra Text is revealed.
        rig.click(60., top + 17.);
        for modifier in [Key::Control, Key::Meta] {
            // Dispatch uses normalized Control for selection. Raw Meta+A is
            // ordinary text input here and would replace the selected draft.
            rig.chord(shortcut_modifier(), "a");
            for key in ["c", "C", "x", "X"] {
                rig.chord(modifier.clone(), key);
            }
            rig.chord(modifier, Key::Insert);
        }
        rig.chord(Key::Shift, Key::Delete);
        rig.clipboard_untouched();
        if revealed {
            // Attempt selection/copy on the revealed Text itself, not just input.
            let position = slint::LogicalPosition::new(45., top + 82.);
            rig.window.dispatch_event(WindowEvent::PointerPressed {
                position,
                button: PointerEventButton::Left,
            });
            rig.window.dispatch_event(WindowEvent::PointerMoved {
                position: slint::LogicalPosition::new(500., top + 82.),
            });
            rig.window.dispatch_event(WindowEvent::PointerReleased {
                position: slint::LogicalPosition::new(500., top + 82.),
                button: PointerEventButton::Left,
            });
            for modifier in [Key::Control, Key::Meta] {
                rig.chord(modifier.clone(), "c");
                rig.chord(modifier, "x");
            }
            rig.clipboard_untouched();
        }
        let before = rig.saved.borrow().len();
        rig.save(top, extra);
        assert_eq!(rig.saved.borrow().len(), before + 1, "Save click missed");
        assert_eq!(
            rig.saved.borrow().last().unwrap(),
            text,
            "Cut must not alter the draft"
        );
        rig.undo_cannot_restore("fresh-after-submit");
    }
    rig.type_draft("fake-before-backend-reset");
    rig.reset();
    rig.undo_cannot_restore("fresh-after-reset");
    rig.type_draft("fake-before-close");
    rig.ui.set_opened(false);
    rig.settle();
    rig.ui.set_opened(true);
    rig.settle();
    rig.undo_cannot_restore("fresh-after-reopen");
    rig.clipboard_untouched();
    composed_private_key_lifecycle(&rig);
    rendered_adapter_evidence(&rig);
}

// Same compiled widget, real settings State and private secret writer. This is
// deliberately synchronous test composition, not Studio event-loop evidence.
fn composed_private_key_lifecycle(rig: &Rig) {
    use super::super::jev::{self, Event, Outcome, Presence, Problem, State};
    use concat_host::{dirs::AppDirs, jev::desktop::DesktopControl};
    use std::{fs, sync::Arc};
    struct Files(AppDirs);
    impl Drop for Files {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0.config);
        }
    }
    let root = std::env::temp_dir().join(format!("concat-widget-composed-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let files = Files(AppDirs {
        config: root.clone(),
        data: root.clone(),
    });
    fs::write(
        root.join("secrets.json"),
        br#"{"jevApiKey":"fake-stored-A","other":"other-sentinel"}"#,
    )
    .unwrap();
    let control = Arc::new(DesktopControl::load(&files.0));
    let state = Rc::new(RefCell::new(State::new(control.snapshot())));
    state.borrow_mut().open(control.snapshot());
    rig.ui.on_draft({
        let state = state.clone();
        let control = control.clone();
        let draft = rig.draft.clone();
        move |present| {
            draft.set(present);
            state
                .borrow_mut()
                .event(Event::DraftPresent(present), control.snapshot());
        }
    });
    rig.ui.on_saved({
        let state = state.clone();
        let control = control.clone();
        let dirs = files.0.clone();
        let saved = rig.saved.clone();
        move |text| {
            saved.borrow_mut().push(text.to_string());
            let (op, ticket, secret) =
                jev::accept_key(&mut state.borrow_mut(), &control, text.as_str()).unwrap();
            let result = jev::run_key(ticket, || {
                concat_host::secrets::save_jev_key(&dirs, &secret)
            });
            state
                .borrow_mut()
                .event(Event::Finished(op, result), control.snapshot());
        }
    });
    rig.ui.on_cleared({
        let state = state.clone();
        let control = control.clone();
        let dirs = files.0.clone();
        move || {
            let (op, ticket) = state.borrow_mut().begin_clear(&control).unwrap();
            let result = jev::run_key(ticket, || concat_host::secrets::forget_jev_key(&dirs));
            state
                .borrow_mut()
                .event(Event::Finished(op, result), control.snapshot());
        }
    });
    let publish_reset = || {
        rig.ui
            .set_reset(i32::try_from(state.borrow().view().draft_reset).unwrap());
        rig.settle();
    };
    publish_reset();
    let masked_height = rig.ui.get_content_height();
    let checks = rig.ui.get_checks();
    let top = rig.type_draft("fake-replacement-B");
    rig.click(300., top + 56.);
    let extra = rig.ui.get_content_height() - masked_height;
    assert!(extra > 8.);
    rig.save(top, extra);
    publish_reset();
    let stored: serde_json::Value =
        serde_json::from_slice(&fs::read(root.join("secrets.json")).unwrap()).unwrap();
    assert_eq!(stored["jevApiKey"], "fake-replacement-B");
    assert_eq!(stored["other"], "other-sentinel");
    let view = state.borrow().view();
    assert_eq!(view.outcome, Some(Outcome::Saved));
    assert_eq!(view.presence, Presence::Present);
    assert!(!view.key_draft_present);
    let returned = serde_json::to_string(&view).unwrap();
    assert!(!returned.contains("fake-stored-A"));
    assert!(!returned.contains("fake-replacement-B"));
    assert_eq!(
        rig.ui.get_content_height(),
        masked_height,
        "revealed Text must be removed"
    );
    rig.undo_cannot_restore("fake-after-composed-save");

    let top = rig.type_draft("fake-clear-unsaved");
    rig.click(300., top + 56.);
    let extra = rig.ui.get_content_height() - masked_height;
    assert!(extra > 8.);
    // Save center + its lower half + spacing + Clear's upper half.
    rig.click(300., top + 128. + extra);
    rig.settle();
    publish_reset();
    assert_eq!(state.borrow().view().outcome, Some(Outcome::Cleared));
    let stored: serde_json::Value =
        serde_json::from_slice(&fs::read(root.join("secrets.json")).unwrap()).unwrap();
    assert!(stored.get("jevApiKey").is_none());
    assert_eq!(stored["other"], "other-sentinel");
    assert_eq!(rig.ui.get_content_height(), masked_height);

    // Failed private write follows the same real submit/reset path.
    fs::write(root.join("secrets.json"), b"[]").unwrap();
    let top = rig.type_draft("fake-failed-write");
    rig.click(300., top + 56.);
    let extra = rig.ui.get_content_height() - masked_height;
    assert!(extra > 8.);
    rig.save(top, extra);
    publish_reset();
    let view = state.borrow().view();
    assert_eq!(view.outcome, Some(Outcome::Failed(Problem::KeyWrite)));
    assert!(view.failure_latched);
    assert!(!view.enabled);
    assert!(!view.key_draft_present);
    assert_eq!(fs::read(root.join("secrets.json")).unwrap(), b"[]");
    assert_eq!(rig.ui.get_content_height(), masked_height);
    rig.undo_cannot_restore("fake-after-composed-error");

    let top = rig.type_draft("fake-close-unsaved");
    rig.click(300., top + 56.);
    assert!(rig.ui.get_content_height() > masked_height);
    state.borrow_mut().close();
    rig.ui.set_opened(false);
    publish_reset();
    assert!(!state.borrow().view().open);
    assert!(!state.borrow().view().key_draft_present);
    state.borrow_mut().open(control.snapshot());
    rig.ui.set_opened(true);
    publish_reset();
    assert_eq!(rig.ui.get_content_height(), masked_height);
    rig.undo_cannot_restore("fake-after-composed-close");
    assert_eq!(
        rig.ui.get_checks(),
        checks,
        "key actions and close/open must never invoke check"
    );
    rig.clipboard_untouched();
    // This does not prove no inference from Studio's query republishing, nor
    // native layout/accessibility. Those require the owning integration layer.
}

fn project_adapter(
    rig: &Rig,
    adapter: &super::Adapter,
    control: &std::sync::Arc<concat_host::jev::desktop::DesktopControl>,
) {
    use super::super::jev::Presence;
    let view = adapter.state.view();
    rig.ui.set_opened(view.open);
    rig.ui.set_active(view.enabled);
    rig.ui.set_busy(view.pending.is_some());
    rig.ui.set_restart(view.failure_latched);
    rig.ui.set_reset(view.draft_reset as i32);
    rig.ui.set_check_enabled(adapter.check_enabled(control));
    rig.ui.set_check_draft(view.key_draft_present);
    rig.ui.set_check_status(adapter.check_status().into());
    rig.ui.set_status(adapter.status().into());
    rig.ui.set_budget(adapter.budget_raw.clone().into());
    rig.ui.set_presence(
        crate::i18n::t(match view.presence {
            Presence::Unknown => "settings.jevUnknown",
            Presence::Absent => "settings.jevAbsent",
            Presence::Present => "settings.jevPresent",
        })
        .into(),
    );
    rig.ui.set_model(adapter.model().into());
    rig.ui.set_usage_month(adapter.usage_month().into());
    rig.ui.set_usage_tokens(adapter.usage_tokens().into());
    rig.ui.set_usage_cost(adapter.usage_cost().into());
    rig.ui.set_usage_budget(adapter.usage_budget().into());
    rig.settle();
}

// These PPMs are observation artifacts, not OCR assertions. The parent must
// inspect them before claiming visible localized wording or glyph coverage.
fn save_render_evidence(rig: &Rig, adapter: &super::Adapter, locale: &str, stage: &str) {
    use std::io::Write;
    assert!(
        rig.ui.get_content_height() <= rig.ui.get_render_height(),
        "capture must include the complete settings column"
    );
    let pixels = rig.frame();
    assert!(
        pixels
            .as_slice()
            .iter()
            .any(|p| p.r != 0 || p.g != 0 || p.b != 0),
        "software frame must contain rendered content"
    );
    let folder = std::env::temp_dir()
        .join("jev-render-evidence")
        .join(std::process::id().to_string())
        .join(locale);
    std::fs::create_dir_all(&folder).unwrap();
    let mut image = std::io::BufWriter::new(
        std::fs::File::create(folder.join(format!("{stage}.ppm"))).unwrap(),
    );
    write!(
        image,
        "P6\n600 {}\n255\n",
        rig.ui.get_render_height() as u32
    )
    .unwrap();
    image.write_all(pixels.as_bytes()).unwrap();
    image.flush().unwrap();
    let metadata = serde_json::json!({
        "locale": locale, "stage": stage, "view": adapter.state.view(),
        "adapterStatus": adapter.status(), "adapterCheckStatus": adapter.check_status(),
        "usageMonth": adapter.usage_month(), "usageTokens": adapter.usage_tokens(),
        "usageCost": adapter.usage_cost(), "usageBudget": adapter.usage_budget(),
        "restartDisclosure": crate::i18n::t("settings.jevRestart"),
        "heartbeat": rig.ui.get_heartbeats(), "contentHeight": rig.ui.get_content_height(),
        "scope": "real software-rendered JevSettings; text visibility requires image inspection; no native/Studio routing claim"
    });
    std::fs::write(
        folder.join(format!("{stage}.json")),
        serde_json::to_vec_pretty(&metadata).unwrap(),
    )
    .unwrap();
}

fn rendered_adapter_evidence(rig: &Rig) {
    use super::super::jev::{self, CheckOutcome, Event, Outcome, Problem};
    use concat_host::{
        AppDirs,
        jev::desktop::{DesktopControl, DesktopPolicy},
    };
    use std::{
        fs,
        io::{Read, Write},
        net::TcpListener,
        sync::{Arc, mpsc},
    };
    let _language = crate::i18n::language_lock();
    // The earlier composed fixture has been removed. Projection/reset must
    // not call back into its captured State or storage paths.
    rig.ui.on_draft(|_| {});
    rig.ui
        .on_saved(|_| panic!("render projection must not submit a key"));
    rig.ui
        .on_cleared(|| panic!("render projection must not clear a key"));
    struct Files(AppDirs);
    impl Drop for Files {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0.config);
        }
    }
    let root =
        std::env::temp_dir().join(format!("concat-jev-render-fixture-{}", std::process::id()));
    fs::create_dir(&root).unwrap();
    let files = Files(AppDirs {
        config: root.clone(),
        data: root,
    });
    let words = rig.ui.global::<I18n>();
    words.on_lookup(|_, key| crate::i18n::t(&key).into());
    words.on_lookup1(|_, key, a| crate::i18n::tf(&key, &[&a]).into());
    words.on_lookup2(|_, key, a, b| crate::i18n::tf(&key, &[&a, &b]).into());
    words.on_lookup_upper(|_, key| crate::i18n::t(&key).to_uppercase().into());
    rig.ui.set_evidence(true);
    rig.ui.set_render_height(2400.);
    rig.window.set_size(slint::PhysicalSize::new(600, 2400));
    for locale in ["en", "zh-TW"] {
        crate::i18n::select(locale, &files.0);
        words.set_lang(locale.into());
        let control = Arc::new(DesktopControl::load(&files.0));
        control
            .save_policy(DesktopPolicy {
                enabled: false,
                monthly_budget_usd: 7.0,
            })
            .unwrap();
        let mut adapter = super::Adapter::new(&control);
        adapter.state.open(control.snapshot()); // no native delivery bridge
        fs::write(files.0.config.join("secrets.json"), b"[]").unwrap();
        let (op, ticket, secret) =
            jev::accept_key(&mut adapter.state, &control, "ts_fake_render_never_publish").unwrap();
        let result = jev::run_key(ticket, || {
            concat_host::secrets::save_jev_key(&files.0, &secret)
        });
        assert_eq!(result, Err(Problem::KeyWrite));
        adapter
            .state
            .event(Event::Finished(op, result), control.snapshot());
        assert_eq!(
            adapter.state.view().outcome,
            Some(Outcome::Failed(Problem::KeyWrite))
        );
        assert!(adapter.state.view().failure_latched);
        assert!(!adapter.status().contains("ts_fake_render"));
        assert!(!adapter.status().contains("secrets.json"));
        project_adapter(rig, &adapter, &control);
        save_render_evidence(rig, &adapter, locale, "save-error-restart");

        let (op, ticket) = adapter.state.begin_clear(&control).unwrap();
        let result = jev::run_key(ticket, || concat_host::secrets::forget_jev_key(&files.0));
        assert_eq!(result, Err(Problem::KeyWrite));
        adapter
            .state
            .event(Event::Finished(op, result), control.snapshot());
        assert_eq!(
            fs::read(files.0.config.join("secrets.json")).unwrap(),
            b"[]"
        );
        assert!(adapter.state.view().failure_latched);
        project_adapter(rig, &adapter, &control);
        save_render_evidence(rig, &adapter, locale, "clear-error-restart");

        let month = concat_host::jev::read_usage(&files.0, 7.0).month;
        let ledger = files.0.data.join("jev-usage").join(format!("{month}.tsv"));
        fs::create_dir_all(&ledger).unwrap(); // deterministic unreadable-file fixture
        let usage = concat_host::jev::read_usage(&files.0, 7.0);
        assert!(usage.spend.is_none());
        let stamp = adapter.state.read_stamp(control.snapshot()).unwrap();
        adapter
            .state
            .event(Event::UsageFinished(stamp, usage), control.snapshot());
        assert_eq!(adapter.usage_budget(), "7");
        assert_eq!(adapter.usage_tokens(), adapter.usage_cost());
        assert_ne!(adapter.usage_tokens(), "0");
        assert_eq!(adapter.state.view().problem, Some(Problem::KeyWrite));
        project_adapter(rig, &adapter, &control);
        save_render_evidence(rig, &adapter, locale, "unreadable-usage");

        // A real explicit check uses a fake saved key and loopback override;
        // never call Adapter::check, whose endpoint is production-only.
        fs::write(
            files.0.config.join("secrets.json"),
            br#"{"jevApiKey":"ts_fake_render_check"}"#,
        )
        .unwrap();
        let before = control.snapshot();
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let address = listener.local_addr().unwrap();
        let (admitted_tx, admitted_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        listener.set_nonblocking(true).unwrap();
        let server = std::thread::spawn(move || {
            for (status, body) in [
                ("200 OK", r#"{"models":[]}"#),
                ("401 Unauthorized", r#"{"error":"ts_fake_render_check"}"#),
            ] {
                let deadline = std::time::Instant::now() + Duration::from_secs(10);
                let mut socket = loop {
                    match listener.accept() {
                        Ok((socket, _)) => break socket,
                        Err(error) if error.kind() == std::io::ErrorKind::WouldBlock => {
                            assert!(
                                std::time::Instant::now() < deadline,
                                "explicit check must connect to loopback"
                            );
                            std::thread::yield_now();
                        }
                        Err(error) => panic!("loopback accept failed: {:?}", error.kind()),
                    }
                };
                socket.set_nonblocking(false).unwrap();
                socket
                    .set_read_timeout(Some(Duration::from_secs(10)))
                    .unwrap();
                socket
                    .set_write_timeout(Some(Duration::from_secs(10)))
                    .unwrap();
                let mut request = Vec::new();
                let mut byte = [0];
                while !request.ends_with(b"\r\n\r\n") {
                    assert_eq!(socket.read(&mut byte).unwrap(), 1);
                    request.push(byte[0]);
                }
                assert!(request.starts_with(b"GET /v1/models HTTP/1.1\r\n"));
                admitted_tx.send(()).unwrap();
                release_rx.recv_timeout(Duration::from_secs(30)).unwrap();
                write!(
                    socket,
                    "HTTP/1.1 {status}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                )
                .unwrap();
                socket.write_all(body.as_bytes()).unwrap();
            }
        });
        let (stamp, capture, work) = adapter.state.begin_check(&control).unwrap();
        let (done_tx, done_rx) = mpsc::channel();
        let dirs = files.0.clone();
        super::check::dispatch(
            work,
            move |work| super::check::run(&dirs, capture, work, Some(&format!("http://{address}"))),
            move |result, work| {
                done_tx.send((result, work)).unwrap();
            },
            |job| {
                std::thread::Builder::new()
                    .spawn(job)
                    .map(|_| ())
                    .map_err(|_| ())
            },
        )
        .unwrap();
        admitted_rx.recv_timeout(Duration::from_secs(10)).unwrap();
        project_adapter(rig, &adapter, &control);
        let heartbeat = rig.ui.get_heartbeats();
        for _ in 0..3 {
            rig.memory.time.set(rig.memory.time.get() + 20);
            rig.frame();
        }
        assert!(
            rig.ui.get_heartbeats() > heartbeat,
            "real UI Timer advances while HTTP response is held"
        );
        assert!(matches!(done_rx.try_recv(), Err(mpsc::TryRecvError::Empty)));
        assert_eq!(adapter.state.view().check_pending, Some(stamp));
        save_render_evidence(rig, &adapter, locale, "checking-held-responsive");
        release_tx.send(()).unwrap();
        let (outcome, work) = done_rx.recv_timeout(Duration::from_secs(10)).unwrap();
        assert_eq!(outcome, CheckOutcome::Success);
        adapter
            .state
            .event(Event::CheckFinished(stamp, outcome), control.snapshot());
        assert_eq!(
            adapter.state.view().check_outcome,
            Some(CheckOutcome::Success)
        );
        assert_eq!(control.snapshot(), before);
        assert!(!adapter.state.view().enabled);
        assert!(
            ledger.is_dir(),
            "unbudgeted check must not repair or record usage"
        );
        project_adapter(rig, &adapter, &control);
        save_render_evidence(rig, &adapter, locale, "check-success-still-off");
        drop(work);

        let (stamp, capture, work) = adapter.state.begin_check(&control).unwrap();
        let dirs = files.0.clone();
        let rejected = std::thread::spawn(move || {
            let outcome =
                super::check::run(&dirs, capture, &work, Some(&format!("http://{address}")));
            (outcome, work)
        });
        admitted_rx.recv_timeout(Duration::from_secs(10)).unwrap();
        release_tx.send(()).unwrap();
        let (outcome, work) = rejected.join().unwrap();
        server.join().unwrap();
        assert_eq!(outcome, CheckOutcome::Unauthorized);
        adapter
            .state
            .event(Event::CheckFinished(stamp, outcome), control.snapshot());
        assert!(!adapter.check_status().contains("ts_fake_render_check"));
        project_adapter(rig, &adapter, &control);
        save_render_evidence(rig, &adapter, locale, "check-failure");
        drop(work);

        let before_validation = control.snapshot();
        adapter.budget(&control, "NaN".to_owned());
        assert_eq!(adapter.state.view().problem, Some(Problem::InvalidBudget));
        assert_eq!(control.snapshot(), before_validation);
        project_adapter(rig, &adapter, &control);
        save_render_evidence(rig, &adapter, locale, "budget-validation-error");
        fs::remove_dir(&ledger).unwrap();
    }
    crate::i18n::select("en", &files.0);
    rig.clipboard_untouched();
}
