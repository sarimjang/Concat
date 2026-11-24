// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah

//! Persisted model-folder policy, independent of model discovery and loading.
use concat_host::AppDirs;
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// Read-only, injectable transcription model discovery.
pub mod resolver;

/// Guarded managed-model mutation destinations.
pub mod managed;

/// Shared location snapshots and operation admission.
pub mod store;
pub use store::{ModelStore, OperationLease, StoreSnapshot};

const FILE: &str = "model-locations.json";

/// Independent overrides. `None` resets only that category to its default.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ModelLocations {
    /// Absolute folder directly containing transcription models.
    pub transcription: Option<PathBuf>,
    /// Absolute folder directly containing TTS models and bundles.
    pub tts: Option<PathBuf>,
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct Document {
    version: u32,
    // deserialize_with makes these required keys, while accepting explicit null.
    #[serde(deserialize_with = "Option::<PathBuf>::deserialize")]
    transcription: Option<PathBuf>,
    #[serde(deserialize_with = "Option::<PathBuf>::deserialize")]
    tts: Option<PathBuf>,
}

impl ModelLocations {
    /// Read the shared configuration without creating folders or discovering models.
    /// Only an absent file defaults; a dangling link or any other read error fails.
    pub fn load(dirs: &AppDirs) -> Result<Self, String> {
        let path = dirs.config.join(FILE);
        let bytes = match std::fs::read(&path) {
            Ok(bytes) => bytes,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                match std::fs::symlink_metadata(&path) {
                    Err(missing) if missing.kind() == std::io::ErrorKind::NotFound => {
                        return Ok(Self::default());
                    }
                    _ => return Err(format!("could not read {}: {error}", path.display())),
                }
            }
            Err(error) => return Err(format!("could not read {}: {error}", path.display())),
        };
        let document: Document = serde_json::from_slice(&bytes)
            .map_err(|error| format!("invalid {}: {error}", path.display()))?;
        if document.version != 1 {
            return Err(format!(
                "unsupported model locations version {} in {}",
                document.version,
                path.display()
            ));
        }
        let locations = Self {
            transcription: document.transcription,
            tts: document.tts,
        };
        locations.validate()?;
        Ok(locations)
    }

    /// Atomically replace the configuration, never mutating this snapshot.
    /// Callers publish a proposed snapshot only after this succeeds. File contents
    /// are synced before replacement; parent-directory power-loss durability is
    /// not promised. Concurrent processes use last successful writer wins.
    pub fn save(&self, dirs: &AppDirs) -> Result<(), String> {
        self.validate()?;
        let bytes = serde_json::to_vec_pretty(&Document {
            version: 1,
            transcription: self.transcription.clone(),
            tts: self.tts.clone(),
        })
        .map_err(|error| format!("could not encode model locations: {error}"))?;
        std::fs::create_dir_all(&dirs.config)
            .map_err(|error| format!("could not create {}: {error}", dirs.config.display()))?;
        let path = dirs.config.join(FILE);
        let mut temporary = Temporary::create(&dirs.config)
            .map_err(|error| format!("could not stage {}: {error}", path.display()))?;
        let file = temporary.file.as_mut().expect("fresh temporary file");
        file.write_all(&bytes)
            .and_then(|()| file.flush())
            .and_then(|()| file.sync_all())
            .map_err(|error| format!("could not write {}: {error}", path.display()))?;
        temporary.file.take();
        // std::fs::rename uses replacement semantics on Unix and Windows;
        // never remove the original first. Close our handle for Windows.
        std::fs::rename(&temporary.path, &path)
            .map_err(|error| format!("could not replace {}: {error}", path.display()))?;
        temporary.committed = true;
        Ok(())
    }

    fn validate(&self) -> Result<(), String> {
        for (name, path) in [("transcription", &self.transcription), ("tts", &self.tts)] {
            if let Some(path) = path {
                if !path.is_absolute() {
                    return Err(format!(
                        "{name} model location must be absolute: {}",
                        path.display()
                    ));
                }
            }
        }
        Ok(())
    }

    /// Resolve the direct transcription root, with no filesystem access.
    pub fn transcription_root(&self, dirs: &AppDirs) -> Result<PathBuf, String> {
        self.validate()?;
        Ok(self
            .transcription
            .clone()
            .unwrap_or_else(|| dirs.data.join("whisper-models")))
    }

    /// Resolve the direct TTS root, with no filesystem access.
    pub fn tts_root(&self, dirs: &AppDirs) -> Result<PathBuf, String> {
        self.validate()?;
        Ok(self
            .tts
            .clone()
            .unwrap_or_else(|| dirs.data.join("tts-models")))
    }
}

// The host's equivalent helper is private and tied to project manifests.
// Exclusive creation plus retry avoids touching any preexisting temp path.
struct Temporary {
    path: PathBuf,
    file: Option<std::fs::File>,
    committed: bool,
}

impl Temporary {
    fn create(root: &Path) -> std::io::Result<Self> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        for _ in 0..128 {
            let nonce = NEXT.fetch_add(1, Ordering::Relaxed);
            let path = root.join(format!(".{FILE}.saving.{}.{nonce}", std::process::id()));
            let mut options = std::fs::OpenOptions::new();
            options.write(true).create_new(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                options.mode(0o600);
            }
            match options.open(&path) {
                Ok(file) => {
                    return Ok(Self {
                        path,
                        file: Some(file),
                        committed: false,
                    });
                }
                Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(error) => return Err(error),
            }
        }
        Err(std::io::Error::new(
            std::io::ErrorKind::AlreadyExists,
            "no unused model locations temporary name",
        ))
    }
}

impl Drop for Temporary {
    fn drop(&mut self) {
        self.file.take();
        if !self.committed {
            let _ = std::fs::remove_file(&self.path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);

    // Retained scratch evidence; never inspect HOME or delete existing files.
    fn dirs() -> AppDirs {
        let root = std::env::temp_dir().join(format!(
            "concat-locations-test-{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir(&root).unwrap();
        AppDirs {
            config: root.join("config"),
            data: root.join("data"),
        }
    }

    #[test]
    // spectra-scenario: model-location / Defaults and independent selection
    fn defaults_are_pure() {
        let dirs = dirs();
        let locations = ModelLocations::load(&dirs).unwrap();
        assert_eq!(locations, ModelLocations::default());
        assert_eq!(
            locations.transcription_root(&dirs).unwrap(),
            dirs.data.join("whisper-models")
        );
        assert_eq!(
            locations.tts_root(&dirs).unwrap(),
            dirs.data.join("tts-models")
        );
        assert!(!dirs.config.exists());
        assert!(!dirs.data.exists());
    }

    #[test]
    // spectra-scenario: model-location / Failed save or invalid configuration
    fn invalid_documents_are_errors() {
        for json in [
            "{",
            "[]",
            "null",
            "{}",
            r#"{"version":2,"transcription":null,"tts":null}"#,
            r#"{"version":1,"transcription":"relative","tts":null}"#,
            r#"{"version":1,"transcription":null,"tts":"relative"}"#,
            r#"{"version":1,"transcription":3,"tts":null}"#,
            r#"{"version":1,"transcription":null}"#,
            r#"{"version":1,"transcription":null,"tts":null,"extra":true}"#,
        ] {
            let dirs = dirs();
            std::fs::create_dir(&dirs.config).unwrap();
            std::fs::write(dirs.config.join(FILE), json).unwrap();
            assert!(ModelLocations::load(&dirs).is_err(), "accepted {json}");
        }
    }

    #[test]
    fn unreadable_is_not_missing() {
        let dirs = dirs();
        std::fs::create_dir_all(dirs.config.join(FILE)).unwrap();
        assert!(ModelLocations::load(&dirs).is_err());
    }

    #[test]
    // spectra-scenario: model-location / Defaults and independent selection
    // spectra-scenario: model-location / Cancel and reset
    fn independent_direct_roots_roundtrip_reset_and_cancel() {
        let dirs = dirs();
        let original_dirs = dirs.clone();
        let mut locations = ModelLocations {
            transcription: Some(dirs.data.join("chosen-stt")),
            tts: Some(dirs.data.join("chosen-tts")),
        };
        locations.save(&dirs).unwrap();
        assert_eq!(ModelLocations::load(&dirs).unwrap(), locations);
        assert_eq!(
            locations.transcription_root(&dirs).unwrap(),
            locations.transcription.clone().unwrap()
        );
        assert_eq!(
            locations.tts_root(&dirs).unwrap(),
            locations.tts.clone().unwrap()
        );
        let mut cancelled = locations.clone();
        cancelled.tts = None;
        drop(cancelled);
        assert_eq!(ModelLocations::load(&dirs).unwrap(), locations);
        locations.transcription = None;
        locations.save(&dirs).unwrap();
        assert_eq!(ModelLocations::load(&dirs).unwrap(), locations);
        assert_eq!(
            locations.tts_root(&dirs).unwrap(),
            dirs.data.join("chosen-tts")
        );
        locations.transcription = Some(dirs.data.join("another-stt"));
        locations.tts = None;
        locations.save(&dirs).unwrap();
        assert_eq!(ModelLocations::load(&dirs).unwrap(), locations);
        assert_eq!(
            locations.tts_root(&dirs).unwrap(),
            dirs.data.join("tts-models")
        );
        assert_eq!(dirs.config, original_dirs.config);
        assert_eq!(dirs.data, original_dirs.data);
        assert!(!dirs.data.exists());
    }

    #[test]
    // spectra-scenario: model-location / Failed save or invalid configuration
    fn invalid_save_preserves_original_and_snapshot() {
        let dirs = dirs();
        let original = ModelLocations::default();
        original.save(&dirs).unwrap();
        let bytes = std::fs::read(dirs.config.join(FILE)).unwrap();
        let candidate = ModelLocations {
            transcription: Some("relative".into()),
            tts: None,
        };
        let snapshot = candidate.clone();
        assert!(candidate.save(&dirs).is_err());
        assert!(candidate.transcription_root(&dirs).is_err());
        assert_eq!(candidate, snapshot);
        assert_eq!(std::fs::read(dirs.config.join(FILE)).unwrap(), bytes);
        assert_eq!(ModelLocations::load(&dirs).unwrap(), original);
    }

    #[test]
    // spectra-scenario: model-location / Failed save or invalid configuration
    fn replace_failure_preserves_destination_and_cleans_own_temp() {
        let dirs = dirs();
        let destination = dirs.config.join(FILE);
        std::fs::create_dir_all(&destination).unwrap();
        std::fs::write(destination.join("sentinel"), b"original").unwrap();
        let candidate = ModelLocations::default();
        assert!(candidate.save(&dirs).is_err());
        assert_eq!(candidate, ModelLocations::default());
        assert_eq!(
            std::fs::read(destination.join("sentinel")).unwrap(),
            b"original"
        );
        assert_eq!(std::fs::read_dir(&dirs.config).unwrap().count(), 1);
    }
}
