// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah and Concat contributors

//! The keys a person brings for outside services: today the one for Jev,
//! TypeSafe's classification model, which `jev` sends with each request.
//!
//! A key is held as a [`Secret`]. It prints as stars, cannot be copied or
//! serialized, and gives its text up only inside this crate, where a
//! request's `Authorization` header is made; so a key does not reach a log
//! line, a settings file or a reply by accident.

use std::fmt;
use std::io::Write;
use std::path::Path;

use crate::dirs::AppDirs;

/// The file in the config folder that holds the keys, as one JSON object.
const FILE: &str = "secrets.json";

/// The entry of [`FILE`] that holds the Jev key.
const JEV_KEY: &str = "jevApiKey";

/// The environment variable [`jev_key_from_env`] reads.
pub const JEV_KEY_VARIABLE: &str = "CONCAT_JEV_API_KEY";

/// The longest key accepted, in characters. TypeSafe's keys are far
/// shorter; the bound only keeps a pasted paragraph from being taken for
/// one.
const KEY_LIMIT: usize = 512;

/// A key for an outside service.
///
/// Made only from visible ASCII: a line break in a key would end the
/// `Authorization` header early and let the rest be read as headers of its
/// own, and a space is a key broken in copying. Prints as `***` with both
/// `{}` and `{:?}`, and is neither `Clone` nor `Serialize`:
///
/// ```compile_fail,E0599
/// let key = concat_host::secrets::Secret::new("ts_abc123").unwrap();
/// let copy = key.clone();
/// ```
///
/// ```compile_fail,E0277
/// let key = concat_host::secrets::Secret::new("ts_abc123").unwrap();
/// let text = serde_json::to_string(&key);
/// ```
pub struct Secret(String);

impl Secret {
    /// The key in `text`, with the space around it trimmed. Refused when
    /// nothing is left, when a character is not visible ASCII (U+0021 to
    /// U+007E), or when it is longer than 512 characters.
    pub fn new(text: &str) -> Result<Secret, KeyError> {
        let text = text.trim();
        if text.is_empty() {
            return Err(KeyError::Empty);
        }
        if !text.chars().all(|c| c.is_ascii_graphic()) {
            return Err(KeyError::NotVisibleAscii);
        }
        if text.len() > KEY_LIMIT {
            return Err(KeyError::TooLong);
        }
        Ok(Secret(text.to_owned()))
    }

    /// The key's text, for the one place that needs it: the header of a
    /// request.
    pub(crate) fn expose(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("***")
    }
}

impl fmt::Display for Secret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("***")
    }
}

/// Why a text is not a key. Says what is wrong with it, never what it was.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyError {
    /// Nothing but space.
    Empty,
    /// A character that is not visible ASCII: a space, a line break, a
    /// letter of another script.
    NotVisibleAscii,
    /// Longer than 512 characters.
    TooLong,
}

impl fmt::Display for KeyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            KeyError::Empty => "the key is empty",
            KeyError::NotVisibleAscii => {
                "the key has a character that is not visible ASCII, such as a space or a line break"
            }
            KeyError::TooLong => "the key is longer than 512 characters",
        })
    }
}

impl std::error::Error for KeyError {}

/// The Jev key saved in `dirs`' config folder, if there is one.
///
/// No file reads as no key. A file that cannot be read, is not a JSON
/// object, or holds a `jevApiKey` that is not a key is an error, which names
/// the file and never quotes it.
pub fn load_jev_key(dirs: &AppDirs) -> Result<Option<Secret>, SecretsError> {
    let path = dirs.config.join(FILE);
    let Some(entries) = read_entries(&path)? else {
        return Ok(None);
    };
    match entries.get(JEV_KEY) {
        None => Ok(None),
        Some(serde_json::Value::String(text)) => Secret::new(text).map(Some).map_err(|error| {
            SecretsError::new(
                &path,
                &format!("has a {JEV_KEY} that is not a key: {error}"),
            )
        }),
        Some(_) => Err(SecretsError::new(
            &path,
            &format!("has a {JEV_KEY} that is not text"),
        )),
    }
}

/// Saves `key` as the Jev key in `dirs`' config folder, readable by its
/// owner alone, and keeps every other entry of the file as it was. On
/// Windows the folder's own permissions, the user's alone, are what keep
/// it.
///
/// A file that cannot be read as a JSON object is reported and left alone:
/// entries that cannot be read cannot be kept, and writing over them could
/// lose whatever someone put there.
pub fn save_jev_key(dirs: &AppDirs, key: &Secret) -> Result<(), SecretsError> {
    let path = dirs.config.join(FILE);
    let mut entries = read_entries(&path)?.unwrap_or_default();
    entries.insert(
        JEV_KEY.to_owned(),
        serde_json::Value::String(key.expose().to_owned()),
    );
    write_entries(&path, &entries)
}

/// Removes the Jev key from `dirs`' config folder, and the file with it when
/// nothing else is left in it. With no key saved there is nothing to do. A
/// file that cannot be read as a JSON object is reported and left alone, as
/// by [`save_jev_key`].
pub fn forget_jev_key(dirs: &AppDirs) -> Result<(), SecretsError> {
    let path = dirs.config.join(FILE);
    let Some(mut entries) = read_entries(&path)? else {
        return Ok(());
    };
    if entries.remove(JEV_KEY).is_none() {
        return Ok(());
    }
    if entries.is_empty() {
        return std::fs::remove_file(&path)
            .map_err(|error| SecretsError::new(&path, &format!("could not be removed: {error}")));
    }
    write_entries(&path, &entries)
}

/// The Jev key in the environment variable `CONCAT_JEV_API_KEY`, for a
/// process with no person at it. A headless Concat that an agent starts
/// takes the agent's own key from here, and never the one saved in
/// `secrets.json`: whatever can start the process would otherwise use that
/// key without having been given it.
///
/// Unset or empty reads as no key. A value that is not a key reads as none
/// too, and is logged without its text.
pub fn jev_key_from_env() -> Option<Secret> {
    match jev_key_from(|name| std::env::var_os(name)) {
        Ok(key) => key,
        Err(problem) => {
            log::warn!("jev: {problem}, so no key is read from it");
            None
        }
    }
}

/// [`jev_key_from_env`] with the environment read through `lookup`: the key,
/// or what is wrong with the variable, in words that do not repeat it.
fn jev_key_from(
    lookup: impl FnOnce(&str) -> Option<std::ffi::OsString>,
) -> Result<Option<Secret>, String> {
    let Some(value) = lookup(JEV_KEY_VARIABLE) else {
        return Ok(None);
    };
    let Some(text) = value.to_str() else {
        return Err(format!("{JEV_KEY_VARIABLE} is not text"));
    };
    match Secret::new(text) {
        Ok(key) => Ok(Some(key)),
        Err(KeyError::Empty) => Ok(None),
        Err(error) => Err(format!("{JEV_KEY_VARIABLE} is not a key: {error}")),
    }
}

/// Why the keys file could not be read or written. Names the file and what
/// went wrong with it, never what is in it.
#[derive(Debug)]
pub struct SecretsError(String);

impl SecretsError {
    fn new(path: &Path, problem: &str) -> SecretsError {
        SecretsError(format!("{} {problem}", path.display()))
    }
}

impl fmt::Display for SecretsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for SecretsError {}

/// The entries of the keys file at `path`, or `None` when there is no file.
fn read_entries(
    path: &Path,
) -> Result<Option<serde_json::Map<String, serde_json::Value>>, SecretsError> {
    let bytes = match std::fs::read(path) {
        Ok(bytes) => bytes,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(error) => {
            return Err(SecretsError::new(
                path,
                &format!("could not be read: {error}"),
            ));
        }
    };
    // serde_json's message can quote the text where it stopped, which here
    // could be a key, so only the place is said.
    match serde_json::from_slice(&bytes) {
        Ok(serde_json::Value::Object(entries)) => Ok(Some(entries)),
        Ok(_) => Err(SecretsError::new(path, "is not a JSON object")),
        Err(error) => Err(SecretsError::new(
            path,
            &format!(
                "is not JSON (line {}, column {})",
                error.line(),
                error.column()
            ),
        )),
    }
}

/// Writes `entries` to `path`, readable by its owner alone, replacing what
/// was there in one step: written beside it and renamed over it, as
/// `concat-server` writes its discovery file, so a reader sees the old file
/// or the new one and never half of either.
fn write_entries(
    path: &Path,
    entries: &serde_json::Map<String, serde_json::Value>,
) -> Result<(), SecretsError> {
    let could_not = |error: &dyn fmt::Display| {
        SecretsError::new(path, &format!("could not be written: {error}"))
    };
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder).map_err(|error| could_not(&error))?;
    }
    let text = serde_json::to_string_pretty(entries).map_err(|error| could_not(&error))?;
    let staging = path.with_extension(format!("json.{}.part", std::process::id()));
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let written = options
        .open(&staging)
        .and_then(|mut file| {
            // The mode above is for a file made now; one left from before
            // with wider permissions is narrowed here.
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                file.set_permissions(std::fs::Permissions::from_mode(0o600))?;
            }
            file.write_all(text.as_bytes())?;
            file.sync_all()
        })
        .and_then(|()| std::fs::rename(&staging, path));
    if let Err(error) = written {
        let _ = std::fs::remove_file(&staging);
        return Err(could_not(&error));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The spec's table: trimmed, then visible ASCII of at most 512
    /// characters.
    #[test]
    fn a_key_is_trimmed_visible_ascii_of_at_most_512_characters() {
        let made = |text: &str| Secret::new(text).map(|key| key.expose().to_owned());
        assert_eq!(made("  ts_abc123  "), Ok("ts_abc123".to_owned()));
        assert_eq!(made(""), Err(KeyError::Empty));
        assert_eq!(made("   "), Err(KeyError::Empty));
        assert_eq!(made("ts_abc\r\nX-Evil: 1"), Err(KeyError::NotVisibleAscii));
        assert_eq!(made("ts abc"), Err(KeyError::NotVisibleAscii));
        assert_eq!(made("ключ"), Err(KeyError::NotVisibleAscii));
        assert_eq!(made(&"a".repeat(513)), Err(KeyError::TooLong));
        assert_eq!(made(&"a".repeat(512)), Ok("a".repeat(512)));
    }

    #[test]
    fn a_key_prints_as_stars() {
        let key = Secret::new("ts_abc123").expect("a valid key");
        assert_eq!(format!("{key}"), "***");
        assert_eq!(format!("{key:?}"), "***");
        // Nor does it show through what holds it.
        assert_eq!(format!("{:?}", Some(&key)), "Some(***)");
    }

    /// A scratch config folder, gone when the first value is dropped.
    fn scratch() -> (tempfile::TempDir, AppDirs) {
        let folder = tempfile::tempdir().expect("a scratch folder");
        let dirs = AppDirs::under(folder.path());
        (folder, dirs)
    }

    fn key(text: &str) -> Secret {
        Secret::new(text).expect("a valid key")
    }

    fn entries(path: &Path) -> serde_json::Value {
        serde_json::from_slice(&std::fs::read(path).expect("the file")).expect("JSON")
    }

    #[cfg(unix)]
    fn mode(path: &Path) -> u32 {
        use std::os::unix::fs::PermissionsExt;
        std::fs::metadata(path)
            .expect("the file")
            .permissions()
            .mode()
            & 0o777
    }

    #[test]
    fn a_saved_key_reads_back_from_a_private_file() {
        let (_folder, dirs) = scratch();
        save_jev_key(&dirs, &key("ts_abc123")).expect("saved");
        let loaded = load_jev_key(&dirs).expect("read").expect("a key");
        assert_eq!(loaded.expose(), "ts_abc123");
        #[cfg(unix)]
        assert_eq!(mode(&dirs.config.join(FILE)), 0o600);
        // The staging file was renamed, not left beside it.
        let names: Vec<_> = std::fs::read_dir(&dirs.config)
            .expect("the folder")
            .map(|entry| entry.expect("an entry").file_name())
            .collect();
        assert_eq!(names, [FILE]);
    }

    #[cfg(unix)]
    #[test]
    fn wider_permissions_are_narrowed() {
        use std::os::unix::fs::PermissionsExt;
        let (_folder, dirs) = scratch();
        let path = dirs.config.join(FILE);
        std::fs::write(&path, "{}").expect("written");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o644)).expect("widened");
        save_jev_key(&dirs, &key("ts_abc123")).expect("saved");
        assert_eq!(mode(&path), 0o600);
    }

    #[test]
    fn other_entries_survive_saving_and_forgetting() {
        let (_folder, dirs) = scratch();
        let path = dirs.config.join(FILE);
        std::fs::write(&path, r#"{"other": 1}"#).expect("written");
        save_jev_key(&dirs, &key("ts_abc123")).expect("saved");
        assert_eq!(
            entries(&path),
            serde_json::json!({"other": 1, "jevApiKey": "ts_abc123"})
        );
        forget_jev_key(&dirs).expect("forgotten");
        assert_eq!(entries(&path), serde_json::json!({"other": 1}));
    }

    #[test]
    fn forgetting_the_only_entry_removes_the_file() {
        let (_folder, dirs) = scratch();
        save_jev_key(&dirs, &key("ts_abc123")).expect("saved");
        forget_jev_key(&dirs).expect("forgotten");
        assert!(!dirs.config.join(FILE).exists());
        assert!(load_jev_key(&dirs).expect("read").is_none());
        // With nothing saved, forgetting is nothing to do.
        forget_jev_key(&dirs).expect("nothing to forget");
    }

    #[test]
    fn no_file_reads_as_no_key() {
        let (_folder, dirs) = scratch();
        assert!(load_jev_key(&dirs).expect("no error").is_none());
    }

    /// Each file, and what it holds that its error must not repeat.
    #[test]
    fn an_unreadable_file_is_an_error_without_its_contents() {
        let (_folder, dirs) = scratch();
        let path = dirs.config.join(FILE);
        for (text, hidden) in [
            ("not json ts_secret_value", "ts_secret_value"),
            (r#"["ts_secret_value"]"#, "ts_secret_value"),
            (r#"{"jevApiKey": "bad key"}"#, "bad key"),
            (r#"{"jevApiKey": 8675309123}"#, "8675309123"),
        ] {
            std::fs::write(&path, text).expect("written");
            let error = load_jev_key(&dirs).expect_err("refused").to_string();
            assert!(error.contains(FILE), "{error}");
            assert!(!error.contains(hidden), "{error}");
        }
    }

    #[test]
    fn a_damaged_file_is_left_alone() {
        let (_folder, dirs) = scratch();
        let path = dirs.config.join(FILE);
        std::fs::write(&path, "not json").expect("written");
        let saving = save_jev_key(&dirs, &key("ts_abc123")).expect_err("refused");
        let forgetting = forget_jev_key(&dirs).expect_err("refused");
        assert!(saving.to_string().contains(FILE), "{saving}");
        assert!(forgetting.to_string().contains(FILE), "{forgetting}");
        assert_eq!(std::fs::read(&path).expect("still there"), b"not json");
    }

    /// With a key saved in the file, the environment source asks for its
    /// one variable and returns what it holds, or nothing.
    #[test]
    fn the_environment_source_reads_only_its_variable() {
        let (_folder, dirs) = scratch();
        save_jev_key(&dirs, &key("ts_file")).expect("saved");

        let mut asked = Vec::new();
        let found = jev_key_from(|name| {
            asked.push(name.to_owned());
            Some("ts_env".into())
        });
        assert_eq!(
            found.expect("no problem").expect("a key").expose(),
            "ts_env"
        );
        assert_eq!(asked, [JEV_KEY_VARIABLE]);

        let unset = jev_key_from(|_| None).expect("no problem");
        assert!(unset.is_none());
    }

    #[test]
    fn an_empty_or_broken_variable_reads_as_no_key() {
        for empty in ["", "   "] {
            let found = jev_key_from(|_| Some(empty.into())).expect("empty is unset");
            assert!(found.is_none());
        }
        for (broken, pieces) in [
            ("ts_abc\r\nX-Evil: 1", ["ts_abc", "X-Evil"]),
            ("ts abc", ["ts abc", "ts abc"]),
            ("ключ", ["ключ", "ключ"]),
        ] {
            let problem = jev_key_from(|_| Some(broken.into())).expect_err("not a key");
            assert!(problem.contains(JEV_KEY_VARIABLE), "{problem}");
            for piece in pieces {
                assert!(!problem.contains(piece), "{problem}");
            }
        }
    }

    #[cfg(unix)]
    #[test]
    fn a_variable_that_is_not_text_reads_as_no_key() {
        use std::os::unix::ffi::OsStringExt;
        let problem = jev_key_from(|_| Some(std::ffi::OsString::from_vec(vec![0x74, 0xff])))
            .expect_err("not text");
        assert!(problem.contains("not text"), "{problem}");
    }
}
