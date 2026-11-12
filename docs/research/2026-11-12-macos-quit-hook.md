# Asking before ⌘Q / Dock Quit on a Mac (spike, concat-egy.2.14)

## Question

The quit confirmation (`Confirm::QuitWhileExporting`, `Studio::ask_before_leaving`) covers the window's own ways out: the title bar, the system's close request, File > Close Window, a version switch, a restart. On a Mac, ⌘Q and the Dock's Quit go through `-[NSApplication terminate:]` instead. That ends the event loop inside AppKit; Slint's `run` never returns, and the only hook left is the loop-ending callback in `concat/src/lib.rs`, which saves the project, stops exports and calls `leave(0)` (upstream issue #437). Running exports are stopped without asking. Can we ask first?

## What the stack does today (read from the sources in the cargo registry)

- Slint 1.18.1 runs on winit 0.30.13 on macOS.
- winit's `EventLoop::new` sets its own `NSApplicationDelegate`, the class `WinitApplicationDelegate` (`winit-0.30.13/src/platform_impl/macos/app_state.rs`). It implements only `applicationDidFinishLaunching:` and `applicationWillTerminate:`. It has no `applicationShouldTerminate:`, so AppKit treats every terminate as "yes".
- winit finds its delegate again with `ApplicationDelegate::get`, which expects the app's delegate to *be* a `WinitApplicationDelegate` (`is_kind_of`). So replacing the delegate with our own object would break winit.
- Concat already links `objc2` 0.6 on macOS (for the pickers in `ios.rs`), so no new crate is needed.

## Options

| | How | Verdict |
| --- | --- | --- |
| A. Add the method to winit's delegate class | At startup on a Mac, once the event loop exists, `class_addMethod(WinitApplicationDelegate, applicationShouldTerminate:, …)` through the objc2 runtime. The method returns `NSTerminateCancel` when `Studio::ask_before_leaving` says it asked, and `NSTerminateNow` otherwise. | **Recommended** |
| B. Replace the delegate | Our own delegate object forwarding to winit's | No: winit's `ApplicationDelegate::get` panics when the delegate is not its class |
| C. `NSTerminateLater` + `replyToApplicationShouldTerminate:` | Keep the terminate pending while the dialog is up | No: AppKit runs the loop in modal-panel mode while a reply is pending, which winit's observers do not expect; Cancel + our own dialog is simpler |
| D. Intercept ⌘Q in the menu | Rebind the Quit item to a window close | Only covers the menu. The Dock's Quit, logout and `osascript quit` still terminate |
| E. Patch winit or Slint | Upstream an `applicationShouldTerminate` hook | Best in the long run, but slow and outside this fork's control. Option A can be removed once it lands |

## Recommended design (option A)

1. A new macOS-only module (for example `concat/src/platform/quit_mac.rs`, about 60–100 lines, estimated). `install()` runs once after `App::new()`, when winit has set its delegate. It looks the class up by name. If it is missing (a later winit renamed it), it logs a warning and leaves today's behaviour. It adds `applicationShouldTerminate:` only if the class does not already respond to it, then calls `setDelegate:` again with the same object so AppKit re-reads which methods the delegate has (AppKit may cache them when the delegate is set; [UNVERIFIED], so re-setting is the cheap, safe step).
2. The method runs on the main thread inside AppKit's event dispatch. It must not hold a `RefCell` borrow across anything that re-enters Slint. It uses the same `try_borrow_mut` guard as the loop-ending hook: when the studio is busy, it answers `NSTerminateNow` and today's path saves the project.
3. When nothing asks (no exports running or waiting), it answers `NSTerminateNow`, and the existing loop-ending hook saves and leaves exactly as now.
4. When `ask_before_leaving(PendingExit::Close)` asks, it publishes the dialog and answers `NSTerminateCancel`. Confirming goes through the dialog's existing `PendingExit::Close` road (`close_window` → `leave`), not through `terminate:` again, so the method never sees a second request. A new `PendingExit::Terminate` is not needed unless review wants different wording ("Quit Concat?" rather than "Close").
5. Logout and shutdown: cancelling makes macOS report "Concat interrupted logout". That is the standard Mac behaviour for an app with unfinished work, and it only happens while exports run.

## Cost and risk

- Code: one small module plus one call in `start`. Estimated under 150 lines with comments, to be confirmed by the diff.
- Tests: the decision (ask or not) is already covered by `quit_confirmation`. The AppKit glue cannot run in `cargo test`. It needs a `human-verify` check in a scratch-HOME window, now possible with `verify-concat window start` (concat-bku): start an export, press ⌘Q, see the dialog, cancel, quit from the Dock, confirm.
- Risk: it depends on winit's private class name. The name lookup fails safe (today's behaviour plus a log line), and a winit bump is a visible event in `Cargo.lock`.
- Ownership: this changes a window behaviour that export-pipeline's quit confirmation describes, so it needs a small Spectra change that MODIFIES that requirement (owner check in BOUNDARIES b first).

## Recommendation

Do option A as a small Spectra change (follow-up bead). Do not do B, C or D. File option E upstream (Slint/winit) when convenient.
