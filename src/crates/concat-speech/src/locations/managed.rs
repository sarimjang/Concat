//! Managed mutation boundaries (no discovery or engine integration).
//!
//! Static checks are repeated immediately before mutation, but are not raceproof
//! against hostile local simultaneous symlink/path swaps. Callers must serialize
//! cooperative operations (the future ModelStore lease), and must not hand paths
//! to untrusted downloaders or retain them for later writes.
use super::resolver::{EnvironmentRoots, Provenance};
use std::path::{Component, Path, PathBuf};

/// A managed root policy, never constructed from a resolved model's path.
/// Relative children must come from the caller's known-model allowlist.
pub struct ManagedRoot {
    root: PathBuf,
    explicit: bool,
    environment: EnvironmentRoots,
}
impl ManagedRoot {
    /// Capture category root and environment without accessing or creating files.
    pub fn new(root: PathBuf, explicit: bool, environment: EnvironmentRoots) -> Self {
        Self {
            root,
            explicit,
            environment,
        }
    }

    // Shared with store Apply so root-only validation uses the exact mutation guards.
    pub(crate) fn boundary(&self) -> Result<PathBuf, String> {
        let root = effective(&self.root)?;
        if let Some(hub) = self.environment.hub()? {
            let hub = effective(&hub)?;
            if root.starts_with(&hub) || hub.starts_with(&root) {
                return Err("managed root overlaps Hugging Face hub".into());
            }
        }
        match std::fs::metadata(&root) {
            Ok(meta) if meta.is_dir() => {
                std::fs::read_dir(&root).map_err(|e| e.to_string())?;
            }
            Err(e) if !self.explicit && e.kind() == std::io::ErrorKind::NotFound => {}
            _ => return Err("managed root unavailable; no fallback permitted".into()),
        }
        Ok(root)
    }

    /// Validate a destination without creating even an absent default root.
    /// Nested bundle paths are supported; absolute paths, traversal and symlinks
    /// below the root are rejected, including symlinks at the final component.
    pub fn destination(&self, child: &Path) -> Result<PathBuf, String> {
        if child.as_os_str().is_empty()
            || child.to_string_lossy().contains('\\')
            || !child
                .components()
                .all(|c| matches!(c, Component::Normal(_)))
        {
            return Err("model child must be a nonempty relative normal path".into());
        }
        let root = self.boundary()?;
        let mut path = root.clone();
        for component in child.components() {
            path.push(component);
            match std::fs::symlink_metadata(&path) {
                Ok(meta) if meta.file_type().is_symlink() => {
                    return Err("symlink in managed model destination".into());
                }
                Ok(_) => {}
                Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
                Err(e) => return Err(e.to_string()),
            }
        }
        let canonical = effective(&path)?;
        if canonical == root || !canonical.starts_with(&root) {
            return Err("model destination escapes managed root".into());
        }
        Ok(canonical)
    }

    /// Explicit write admission. Creates parents only after guards pass, then
    /// revalidates before invoking a trusted downloader. Any partial-file path
    /// must independently use this API; this is not a sandbox for the callback.
    pub fn with_write_destination(
        &self,
        child: &Path,
        write: impl FnOnce(&Path) -> Result<(), String>,
    ) -> Result<(), String> {
        let destination = self.destination(child)?;
        std::fs::create_dir_all(destination.parent().ok_or("missing parent")?)
            .map_err(|e| e.to_string())?;
        let checked = self.destination(child)?;
        if checked != destination {
            return Err("managed destination changed".into());
        }
        write(&checked)
    }

    /// Explicit removal of a known managed model file or bundle. Never accepts
    /// a resolved absolute path as ownership; borrowed provenance always fails.
    /// Missing models return an error. Root directories are never removed.
    pub fn remove(&self, child: &Path, provenance: Provenance) -> Result<(), String> {
        if provenance != Provenance::Managed {
            return Err("borrowed models cannot be removed".into());
        }
        let path = self.destination(child)?;
        let metadata = std::fs::symlink_metadata(&path).map_err(|e| e.to_string())?;
        if metadata.file_type().is_symlink() {
            return Err("model changed to symlink".into());
        }
        if metadata.is_dir() {
            validate_bundle(&path)?;
            if self.destination(child)? != path {
                return Err("managed boundary changed".into());
            }
            std::fs::remove_dir_all(path).map_err(|e| e.to_string())
        } else if metadata.is_file() {
            if self.destination(child)? != path {
                return Err("managed boundary changed".into());
            }
            std::fs::remove_file(path).map_err(|e| e.to_string())
        } else {
            Err("model is neither file nor bundle".into())
        }
    }
}

// Refuse links within bundles too. Never traverse them while validating/removing.
fn validate_bundle(path: &Path) -> Result<(), String> {
    for entry in std::fs::read_dir(path).map_err(|e| e.to_string())? {
        let entry = entry.map_err(|e| e.to_string())?;
        let kind = entry.file_type().map_err(|e| e.to_string())?;
        if kind.is_symlink() {
            return Err("symlink inside managed bundle".into());
        }
        if kind.is_dir() {
            validate_bundle(&entry.path())?;
        } else if !kind.is_file() {
            return Err("special file inside managed bundle".into());
        }
    }
    Ok(())
}

// Canonicalize the nearest existing ancestor, retaining missing normal suffixes.
// Reject traversal before inspecting disk, rather than normalizing '..' across
// a symlink or nonexistent component. Dangling links fail closed.
fn effective(path: &Path) -> Result<PathBuf, String> {
    if !path.is_absolute() || path.components().any(|c| matches!(c, Component::ParentDir)) {
        return Err("root must be absolute without parent traversal".into());
    }
    match std::fs::symlink_metadata(path) {
        Ok(_) => path.canonicalize().map_err(|e| e.to_string()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            let parent = path.parent().ok_or("no existing ancestor")?;
            let ancestor = effective(parent)?;
            if ancestor.exists() && !ancestor.is_dir() {
                return Err("ancestor is not a directory".into());
            }
            Ok(ancestor.join(path.file_name().ok_or("invalid missing component")?))
        }
        Err(e) => Err(e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::super::resolver::{ModelManifest, resolve};
    use super::*;
    use std::fs;
    fn scratch() -> PathBuf {
        let p = std::env::temp_dir().join(format!(
            "concat-mutation-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&p).unwrap();
        p
    }
    fn env(hub: &Path) -> EnvironmentRoots {
        EnvironmentRoots {
            hf_hub_cache: Some(hub.as_os_str().into()),
            ..Default::default()
        }
    }
    #[test]
    fn fake_fetch_and_managed_file_bundle_removal() {
        let base = scratch();
        let root = base.join("data/models");
        let m = ManagedRoot::new(root.clone(), false, env(&base.join("hub")));
        assert!(m.destination(Path::new("whisper.bin")).is_ok());
        assert!(!root.exists());
        m.with_write_destination(Path::new("whisper.bin"), |p| {
            fs::write(p, b"abc").map_err(|e| e.to_string())
        })
        .unwrap();
        assert_eq!(fs::read(root.join("whisper.bin")).unwrap(), b"abc");
        m.with_write_destination(Path::new("bundle/weights"), |p| {
            fs::write(p, b"abc").map_err(|e| e.to_string())
        })
        .unwrap();
        m.remove(Path::new("whisper.bin"), Provenance::Managed)
            .unwrap();
        m.remove(Path::new("bundle"), Provenance::Managed).unwrap();
        assert!(root.is_dir());
        assert!(!root.join("bundle").exists());
    }
    #[test]
    fn unavailable_explicit_and_invalid_children_never_create_default() {
        let base = scratch();
        let root = base.join("default");
        let m = ManagedRoot::new(root.clone(), true, env(&base.join("hub")));
        assert!(
            m.with_write_destination(Path::new("model"), |_| panic!("must not fetch"))
                .is_err()
        );
        assert!(!root.exists());
        let m = ManagedRoot::new(root.clone(), false, env(&base.join("hub")));
        for p in [
            "",
            ".",
            "../escape",
            "nested/../../escape",
            "/absolute",
            "nested/../model",
            "a\\b",
        ] {
            assert!(
                m.with_write_destination(Path::new(p), |_| panic!("must not fetch"))
                    .is_err(),
                "{p}"
            );
        }
        assert!(!root.exists());
        let bad = ManagedRoot::new(
            base.join("missing/../escape"),
            false,
            env(&base.join("hub")),
        );
        assert!(bad.destination(Path::new("model")).is_err());
    }
    #[test]
    // spectra-scenario: model-location / Valid snapshot blob and invalid candidates
    // spectra-scenario: model-location / Borrowed deletion and escaped paths
    fn borrowed_delete_preserves_hash_and_resolution_does_not_copy() {
        let base = scratch();
        let hub = base.join("hub");
        let snapshot = hub.join("models--ggerganov--whisper.cpp/snapshots/rev");
        fs::create_dir_all(&snapshot).unwrap();
        let file = snapshot.join("model.bin");
        fs::write(&file, b"abc").unwrap();
        let hash = concat_host::models::sha256(&file).unwrap();
        let root = base.join("managed");
        let environment = env(&hub);
        let result = resolve(
            &ModelManifest {
                id: "test",
                file: "model.bin",
                bytes: 3,
                sha256: &hash,
            },
            &root,
            false,
            &environment,
        )
        .unwrap()
        .model
        .unwrap();
        assert_eq!(result.provenance, Provenance::HuggingFaceBorrowed);
        let m = ManagedRoot::new(root.clone(), false, environment);
        assert!(m.remove(&result.path, result.provenance).is_err());
        assert!(
            m.remove(Path::new("model.bin"), Provenance::HuggingFaceBorrowed)
                .is_err()
        );
        assert_eq!(concat_host::models::sha256(&file).unwrap(), hash);
        assert!(!root.exists());
    }
    #[cfg(unix)]
    #[test]
    // spectra-scenario: model-location / Borrowed deletion and escaped paths
    fn overlaps_aliases_and_symlink_escapes_are_rechecked() {
        use std::os::unix::fs::symlink;
        let base = scratch();
        let hub = base.join("hub");
        fs::create_dir(&hub).unwrap();
        let alias = base.join("alias");
        symlink(&hub, &alias).unwrap();
        for root in [
            base.clone(),
            hub.clone(),
            hub.join("absent/models"),
            alias.clone(),
            alias.join("absent/models"),
        ] {
            assert!(
                ManagedRoot::new(root, false, env(&hub))
                    .destination(Path::new("model"))
                    .is_err()
            );
        }
        let root = base.join("managed");
        fs::create_dir(&root).unwrap();
        let outside = base.join("outside");
        fs::create_dir(&outside).unwrap();
        fs::write(outside.join("file"), b"abc").unwrap();
        let m = ManagedRoot::new(root.clone(), true, env(&hub));
        for (name, target) in [
            ("nested", outside.clone()),
            ("model.partial", outside.join("file")),
            ("model", outside.join("file")),
            ("bundle", outside.clone()),
        ] {
            symlink(target, root.join(name)).unwrap();
            assert!(m.destination(Path::new(name)).is_err());
            assert!(m.remove(Path::new(name), Provenance::Managed).is_err());
        }
        assert!(m.destination(Path::new("nested/new/file")).is_err());
        assert!(m.destination(Path::new("later")).is_ok());
        symlink(&outside, root.join("later")).unwrap();
        assert!(
            m.with_write_destination(Path::new("later/file"), |_| panic!("escape"))
                .is_err()
        );
        assert_eq!(fs::read(outside.join("file")).unwrap(), b"abc");
        assert!(
            ManagedRoot::new(root, true, env(&alias.join("../hub")))
                .destination(Path::new("ok"))
                .is_err()
        );
    }
}
