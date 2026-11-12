//! What an edit has to tell its caller beside its result - a mask box
//! widened to the smallest a mask holds, say (clip-mask, "Pixel rectangle
//! refusals"). Collected on the editing thread while a command runs:
//! [`crate::editor::Editor`] clears them as each edit begins, and the
//! caller takes them when it ends.

use std::cell::RefCell;

thread_local! {
    static NOTES: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// Adds a sentence for the caller, once however often it is said.
pub(crate) fn note(sentence: &str) {
    NOTES.with(|notes| {
        let mut notes = notes.borrow_mut();
        if !notes.iter().any(|said| said == sentence) {
            notes.push(sentence.to_owned());
        }
    });
}

/// The sentences said since the last take, oldest first; none left behind.
pub fn take() -> Vec<String> {
    NOTES.with(|notes| std::mem::take(&mut *notes.borrow_mut()))
}
