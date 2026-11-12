//! ⌘Q, the Dock's Quit and a logout ask about running exports first, as the
//! window's own ways out do (export-queue, "Window asks before quitting
//! while exports run"; docs/research/2026-11-12-macos-quit-hook.md).
//!
//! They reach the app as `-[NSApplication terminate:]`, which asks the
//! application delegate `applicationShouldTerminate:` and takes no answer
//! as "yes". The delegate is winit's own class, and winit finds it again by
//! class, so it cannot be replaced: the method is added to that class.

use std::ffi::CStr;
use std::panic::{AssertUnwindSafe, catch_unwind};

use objc2::ffi;
use objc2::msg_send;
use objc2::runtime::{AnyClass, AnyObject, Imp, Sel};
use objc2::sel;

/// `NSTerminateCancel`: the app stays.
const TERMINATE_CANCEL: usize = 0;
/// `NSTerminateNow`: the app quits.
const TERMINATE_NOW: usize = 1;

/// Gives winit's application delegate the terminate question. Once, on
/// the main thread, after the window is made: winit sets its delegate as
/// its event loop is built. Without the class - a later winit renamed it -
/// terminate quits at once, as before, and a line says so.
pub(crate) fn install() {
    if !install_into(c"WinitApplicationDelegate") {
        log::warn!(
            "quit: ⌘Q and the Dock's Quit will not ask about exports - \
             winit's application delegate class was not found or already answers"
        );
    }
}

/// Adds `applicationShouldTerminate:` to `class` when it lacks one, then
/// hands the application its delegate again, so AppKit reads afresh which
/// methods the delegate has. Whether it added the method.
fn install_into(class: &CStr) -> bool {
    let Some(class) = AnyClass::get(class) else {
        return false;
    };
    let selector = sel!(applicationShouldTerminate:);
    if class.responds_to(selector) {
        return false;
    }
    let answer: unsafe extern "C-unwind" fn(*mut AnyObject, Sel, *mut AnyObject) -> usize =
        should_terminate;
    // SAFETY: the runtime calls the method with the signature the type
    // encoding states - an NSUInteger back, `self`, `_cmd` and the sender -
    // which is `should_terminate`'s; `Imp` is the runtime's untyped form of
    // any method's function pointer.
    let added = unsafe {
        let imp: Imp = std::mem::transmute(answer);
        ffi::class_addMethod(
            std::ptr::from_ref(class).cast_mut(),
            selector,
            imp,
            c"Q@:@".as_ptr(),
        )
    }
    .as_bool();
    if added {
        delegate_again();
    }
    added
}

/// `[NSApp setDelegate:[NSApp delegate]]`.
fn delegate_again() {
    let Some(application) = AnyClass::get(c"NSApplication") else {
        return;
    };
    // SAFETY: both are AppKit's documented messages on the main thread,
    // with the types AppKit declares; the delegate set is the one read.
    unsafe {
        let app: *mut AnyObject = msg_send![application, sharedApplication];
        if app.is_null() {
            return;
        }
        let delegate: *mut AnyObject = msg_send![app, delegate];
        if !delegate.is_null() {
            let _: () = msg_send![app, setDelegate: delegate];
        }
    }
}

/// The method AppKit calls on terminate, inside its event dispatch on the
/// main thread. A panic must not cross into AppKit: it quits as before.
unsafe extern "C-unwind" fn should_terminate(
    _this: *mut AnyObject,
    _cmd: Sel,
    _sender: *mut AnyObject,
) -> usize {
    reply(catch_unwind(AssertUnwindSafe(ask)).unwrap_or(None))
}

/// Shows the export confirmation when exports run or wait, as the
/// close-window menu item does; whether it did. None when the window is
/// gone or in the middle of another event: the studio is borrowed, and the
/// loop-ending hook saves the project on the way out as before.
fn ask() -> Option<bool> {
    let mut asked = None;
    crate::host::Shell::with(|shell, app| {
        if shell.studio.try_borrow_mut().is_err() {
            return;
        }
        asked = Some(crate::asked_before_leaving(shell, &app));
    });
    asked
}

/// What AppKit is told: stay only when the confirmation was shown.
fn reply(asked: Option<bool>) -> usize {
    if asked == Some(true) {
        TERMINATE_CANCEL
    } else {
        TERMINATE_NOW
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The test process never builds winit's event loop, so its delegate
    /// class does not exist: installing does nothing.
    #[test]
    fn install_without_the_delegate_class_does_nothing() {
        assert!(!install_into(c"WinitApplicationDelegate"));
    }

    /// Cancel only when the confirmation was shown; quit when nothing ran
    /// and when the window was too busy to be asked.
    #[test]
    fn the_reply_cancels_only_when_it_asked() {
        assert_eq!(reply(Some(true)), TERMINATE_CANCEL);
        assert_eq!(reply(Some(false)), TERMINATE_NOW);
        assert_eq!(reply(None), TERMINATE_NOW);
        assert_eq!((TERMINATE_CANCEL, TERMINATE_NOW), (0, 1));
    }
}
