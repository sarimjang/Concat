// SPDX-License-Identifier: AGPL-3.0-or-later
// SPDX-FileCopyrightText: 2026 Jareer Abdullah
//! Read-only discovery. Call on a worker; no caching or engine integration.
#![allow(missing_docs)]
use std::ffi::OsString;
use std::path::{Path, PathBuf};

#[derive(Clone, Debug)]
pub struct ModelManifest<'a> {
    pub id: &'a str,
    pub file: &'a str,
    pub bytes: u64,
    pub sha256: &'a str,
}
#[derive(Clone, Debug, Default)]
pub struct EnvironmentRoots {
    pub hf_hub_cache: Option<OsString>,
    pub hf_home: Option<OsString>,
    pub home: Option<OsString>,
}
impl EnvironmentRoots {
    pub fn hub(&self) -> Result<Option<PathBuf>, String> {
        for (name, value, suffix) in [
            ("HF_HUB_CACHE", &self.hf_hub_cache, ""),
            ("HF_HOME", &self.hf_home, "hub"),
            ("HOME", &self.home, ".cache/huggingface/hub"),
        ] {
            if let Some(value) = value.as_ref().filter(|v| !v.is_empty()) {
                let path = PathBuf::from(value);
                if !path.is_absolute() {
                    return Err(format!("{name} must be absolute: {}", path.display()));
                }
                return Ok(Some(path.join(suffix)));
            }
        }
        Ok(None)
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Provenance {
    Managed,
    HuggingFaceBorrowed,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileIdentity {
    pub bytes: u64,
    pub modified: std::time::SystemTime,
    #[cfg(unix)]
    pub device: u64,
    #[cfg(unix)]
    pub inode: u64,
    #[cfg(unix)]
    pub changed: (i64, i64),
}
#[derive(Clone, Debug)]
pub struct ResolvedModel {
    pub id: String,
    pub path: PathBuf,
    /// Original selected filename, before canonicalizing a snapshot/blob link.
    pub reference_path: PathBuf,
    pub provenance: Provenance,
    pub identity: FileIdentity,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InvalidReason {
    Path(String),
    NotRegular,
    Size { expected: u64, actual: u64 },
    Digest,
    Changed,
    Read(String),
}
#[derive(Clone, Debug)]
pub struct InvalidCandidate {
    pub path: PathBuf,
    pub reason: InvalidReason,
}
#[derive(Clone, Debug, Default)]
pub struct Resolution {
    pub model: Option<ResolvedModel>,
    pub invalid_candidates: Vec<InvalidCandidate>,
}

pub fn resolve(
    manifest: &ModelManifest<'_>,
    managed: &Path,
    explicit_managed: bool,
    env: &EnvironmentRoots,
) -> Result<Resolution, String> {
    resolve_with_hash(
        manifest,
        managed,
        explicit_managed,
        env,
        concat_host::models::sha256,
    )
}

const REPO: &str = "models--ggerganov--whisper.cpp";

pub fn identity(path: &Path) -> Result<FileIdentity, InvalidReason> {
    let meta = std::fs::metadata(path).map_err(|e| InvalidReason::Read(e.to_string()))?;
    if !meta.is_file() {
        return Err(InvalidReason::NotRegular);
    }
    #[cfg(unix)]
    use std::os::unix::fs::MetadataExt;
    Ok(FileIdentity {
        bytes: meta.len(),
        modified: meta
            .modified()
            .map_err(|e| InvalidReason::Read(e.to_string()))?,
        #[cfg(unix)]
        device: meta.dev(),
        #[cfg(unix)]
        inode: meta.ino(),
        #[cfg(unix)]
        changed: (meta.ctime(), meta.ctime_nsec()),
    })
}

// Missing roots are not errors unless explicitly configured. Broken links are errors.
fn directory(path: &Path, required: bool) -> Result<Option<PathBuf>, String> {
    let canonical = directory_metadata(path, required)?;
    if let Some(path) = &canonical {
        std::fs::read_dir(path).map_err(|e| format!("cannot read root {}: {e}", path.display()))?;
    }
    Ok(canonical)
}

// Fixed-count metadata checks for UI cache admission; never opens/enumerates directories.
fn directory_metadata(path: &Path, required: bool) -> Result<Option<PathBuf>, String> {
    match std::fs::symlink_metadata(path) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound && !required => return Ok(None),
        Err(e) => {
            return Err(format!(
                "cannot access model root {}; choose an existing readable directory: {e}",
                path.display()
            ));
        }
        Ok(_) => {}
    }
    let canonical = path
        .canonicalize()
        .map_err(|e| format!("cannot resolve root {}: {e}", path.display()))?;
    if !canonical.is_dir() {
        return Err(format!("model root is not a directory: {}", path.display()));
    }
    Ok(Some(canonical))
}

/// Metadata-only cache admission. A verified target must still be selected by
/// the current physical roots and filename; this never hashes model contents.
pub(crate) fn cached_selection_current(
    model: &ResolvedModel,
    manifest: &ModelManifest<'_>,
    managed: &Path,
    explicit: bool,
    env: &EnvironmentRoots,
) -> bool {
    let current = || -> Result<bool, String> {
        if model.id != manifest.id || identity(&model.path).ok().as_ref() != Some(&model.identity) {
            return Ok(false);
        }
        let managed = directory_metadata(managed, explicit)?;
        if let Some(root) = managed {
            let candidate = root.join(manifest.file);
            match std::fs::symlink_metadata(&candidate) {
                Ok(_) => {
                    return Ok(model.provenance == Provenance::Managed
                        && model.path.starts_with(&root)
                        && candidate.canonicalize().ok().as_ref() == Some(&model.path));
                }
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
                Err(_) => return Ok(false),
            }
        }
        if model.provenance != Provenance::HuggingFaceBorrowed {
            return Ok(false);
        }
        let Some(hub) = env.hub()? else {
            return Ok(false);
        };
        let Some(hub) = directory_metadata(&hub, false)? else {
            return Ok(false);
        };
        let Some(repo) = directory_metadata(&hub.join(REPO), false)? else {
            return Ok(false);
        };
        if !repo.starts_with(&hub) || !model.path.starts_with(&repo) {
            return Ok(false);
        }
        let Some(snapshots) = directory_metadata(&repo.join("snapshots"), false)? else {
            return Ok(false);
        };
        if !snapshots.starts_with(&repo) {
            return Ok(false);
        }
        // Check only the selected reference and its known ancestors. If it
        // vanished, a worker may find another revision; the UI must not scan.
        let reference = &model.reference_path;
        let Some(revision) = reference.parent() else {
            return Ok(false);
        };
        Ok(
            reference.file_name() == Some(std::ffi::OsStr::new(manifest.file))
                && revision.parent() == Some(snapshots.as_path())
                && std::fs::symlink_metadata(revision).is_ok_and(|m| m.is_dir())
                && revision
                    .canonicalize()
                    .is_ok_and(|path| path.starts_with(&snapshots))
                && reference.canonicalize().ok().as_ref() == Some(&model.path),
        )
    };
    current().unwrap_or(false)
}

fn verify<F: Fn(&Path) -> Result<String, String>>(
    path: &Path,
    boundary: &Path,
    m: &ModelManifest<'_>,
    hash: &F,
) -> Result<(PathBuf, FileIdentity), InvalidReason> {
    let canonical = path
        .canonicalize()
        .map_err(|e| InvalidReason::Path(e.to_string()))?;
    if !canonical.starts_with(boundary) {
        return Err(InvalidReason::Path("target escapes repository/root".into()));
    }
    let before = identity(&canonical)?;
    if before.bytes != m.bytes {
        return Err(InvalidReason::Size {
            expected: m.bytes,
            actual: before.bytes,
        });
    }
    let digest = hash(&canonical).map_err(InvalidReason::Read)?;
    let after = identity(&canonical)?;
    if before != after || path.canonicalize().ok().as_ref() != Some(&canonical) {
        return Err(InvalidReason::Changed);
    }
    if digest != m.sha256 {
        return Err(InvalidReason::Digest);
    }
    Ok((canonical, after))
}

fn resolve_with_hash<F: Fn(&Path) -> Result<String, String>>(
    m: &ModelManifest<'_>,
    managed: &Path,
    explicit: bool,
    env: &EnvironmentRoots,
    hash: F,
) -> Result<Resolution, String> {
    // The injected manifest is the allowlist, never a request-derived filename.
    if m.id.is_empty()
        || m.file.is_empty()
        || m.file.contains(['/', '\\'])
        || m.file == "."
        || m.file == ".."
        || Path::new(m.file).components().count() != 1
        || m.sha256.len() != 64
        || !m
            .sha256
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
    {
        return Err(
            "invalid known-model manifest: require a fixed filename and lowercase SHA-256".into(),
        );
    }
    if !managed.is_absolute() {
        return Err("managed root must be absolute".into());
    }
    let mut result = Resolution::default();
    if let Some(root) = directory(managed, explicit)? {
        let path = root.join(m.file);
        match std::fs::symlink_metadata(&path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(format!("cannot read managed model {}: {e}", path.display())),
            Ok(_) => {
                let (path, identity) = verify(&path, &root, m, &hash).map_err(|e| {
                    format!("invalid/unreadable managed model {}: {e:?}", path.display())
                })?;
                result.model = Some(ResolvedModel {
                    id: m.id.into(),
                    reference_path: root.join(m.file),
                    path,
                    provenance: Provenance::Managed,
                    identity,
                });
                return Ok(result);
            }
        }
    }
    let Some(hub) = env.hub()? else {
        return Ok(result);
    };
    let Some(hub) = directory(&hub, false)? else {
        return Ok(result);
    };
    let Some(repo) = directory(&hub.join(REPO), false)? else {
        return Ok(result);
    };
    if !repo.starts_with(&hub) {
        return Err("repository root escapes Hugging Face root".into());
    }
    let Some(snapshots) = directory(&repo.join("snapshots"), false)? else {
        return Ok(result);
    };
    if !snapshots.starts_with(&repo) {
        return Err("snapshots root escapes repository".into());
    }
    let mut revisions = std::fs::read_dir(&snapshots)
        .map_err(|e| format!("cannot enumerate snapshots: {e}"))?
        .collect::<Result<Vec<_>, _>>()
        .map_err(|e| format!("cannot enumerate revision: {e}"))?;
    revisions.sort_by_key(|entry| entry.file_name());
    for entry in revisions {
        let revision = entry.path();
        let metadata = std::fs::symlink_metadata(&revision)
            .map_err(|e| format!("cannot inspect revision {}: {e}", revision.display()))?;
        if !metadata.is_dir() {
            continue;
        }
        let path = revision.join(m.file);
        match std::fs::symlink_metadata(&path) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            _ => {}
        }
        match verify(&path, &repo, m, &hash) {
            Ok((path, identity)) => {
                result.model = Some(ResolvedModel {
                    id: m.id.into(),
                    reference_path: revision.join(m.file),
                    path,
                    provenance: Provenance::HuggingFaceBorrowed,
                    identity,
                });
                break;
            }
            Err(reason) => result
                .invalid_candidates
                .push(InvalidCandidate { path, reason }),
        }
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    const SHA: &str = "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad";
    fn manifest() -> ModelManifest<'static> {
        ModelManifest {
            id: "test",
            file: "ggml-test.bin",
            bytes: 3,
            sha256: SHA,
        }
    }
    fn fixture() -> (PathBuf, PathBuf, EnvironmentRoots) {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!(
            "concat-resolver-{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&root).unwrap();
        let hub = root.join("hub");
        std::fs::create_dir(&hub).unwrap();
        let env = EnvironmentRoots {
            hf_hub_cache: Some(hub.into_os_string()),
            ..Default::default()
        };
        (root.join("managed"), root, env)
    }
    fn candidate(root: &Path, rev: &str, bytes: &[u8]) -> PathBuf {
        let p = root
            .join("hub/models--ggerganov--whisper.cpp/snapshots")
            .join(rev)
            .join(manifest().file);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(&p, bytes).unwrap();
        p
    }
    #[cfg(unix)]
    #[test]
    // spectra-scenario: model-location / Verification and replacement
    fn cached_reference_removal_is_stale_even_with_another_reference_to_same_blob() {
        let (managed, root, env) = fixture();
        let first = candidate(&root, "a", b"abc");
        let second = candidate(&root, "b", b"abc");
        let blob = root.join("hub").join(REPO).join("blobs/model");
        std::fs::create_dir_all(blob.parent().unwrap()).unwrap();
        std::fs::write(&blob, b"abc").unwrap();
        for path in [&first, &second] {
            std::fs::remove_file(path).unwrap();
            std::os::unix::fs::symlink(&blob, path).unwrap();
        }
        let model = resolve(&manifest(), &managed, false, &env)
            .unwrap()
            .model
            .unwrap();
        assert!(cached_selection_current(
            &model,
            &manifest(),
            &managed,
            false,
            &env
        ));
        std::fs::rename(&first, first.with_extension("moved")).unwrap();
        assert_eq!(identity(&blob).unwrap(), model.identity);
        assert!(
            !cached_selection_current(&model, &manifest(), &managed, false, &env),
            "UI must not search another revision to repair a lost reference"
        );
        let model = resolve(&manifest(), &managed, false, &env)
            .unwrap()
            .model
            .unwrap();
        assert!(cached_selection_current(
            &model,
            &manifest(),
            &managed,
            false,
            &env
        ));
        assert_eq!(
            model.reference_path,
            second
                .parent()
                .unwrap()
                .canonicalize()
                .unwrap()
                .join(manifest().file)
        );
        let revision = second.parent().unwrap();
        let moved = root.join("moved-revision");
        std::fs::rename(revision, &moved).unwrap();
        std::os::unix::fs::symlink(&moved, revision).unwrap();
        assert_eq!(second.canonicalize().unwrap(), model.path);
        assert!(
            !cached_selection_current(&model, &manifest(), &managed, false, &env),
            "revision directory symlinks must not be admitted"
        );
        std::fs::remove_file(revision).unwrap();
        std::fs::rename(&moved, revision).unwrap();
        std::fs::remove_file(&second).unwrap();
        assert!(!cached_selection_current(
            &model,
            &manifest(),
            &managed,
            false,
            &env
        ));
        assert!(blob.exists());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    // spectra-scenario: model-location / Verification and replacement
    fn identity_change_during_hash_is_rejected() {
        let (managed, root, env) = fixture();
        candidate(&root, "a", b"abc");
        let result = resolve_with_hash(&manifest(), &managed, false, &env, |p| {
            let digest = concat_host::models::sha256(p)?;
            std::fs::write(p, b"abcd").unwrap();
            Ok(digest)
        })
        .unwrap();
        assert!(result.model.is_none());
        assert_eq!(result.invalid_candidates[0].reason, InvalidReason::Changed);
    }
    #[test]
    fn known_model_exact_sizes_are_locally_grounded() {
        // Seven existing entries derive exact bytes/digests from the mirror manifest.
        // Large-v3 derives from the preceding change's measured local source.
        let source = include_str!("../transcribe.rs");
        let table = source
            .split("const KNOWN_MODELS:")
            .nth(1)
            .unwrap()
            .split("\n];")
            .next()
            .unwrap();
        let mirror = include_str!("../../../../../models/manifest.toml");
        let mut count = 0;
        for block in table.split("KnownModel {").skip(1) {
            let field = |name: &str| {
                block
                    .split(name)
                    .nth(1)
                    .unwrap()
                    .split(',')
                    .next()
                    .unwrap()
                    .trim()
                    .trim_matches('"')
            };
            let id = field("id: ");
            let bytes = field("approx_bytes: ").replace('_', "");
            let sha = field("sha256: ");
            if id == "large-v3" {
                assert_eq!(bytes, "3095033483");
                assert_eq!(
                    sha,
                    "64d182b440b98d5203c4f9bd541544d84c605196c4f7b845dfa11fb23594d1e2"
                );
            } else {
                let filename = format!("file = \"ggml-{id}.bin\"");
                let entry = mirror
                    .split("[[model]]")
                    .find(|e| e.contains(&filename))
                    .unwrap();
                assert!(entry.contains(&format!("bytes = {bytes}\n")));
                assert!(entry.contains(&format!("sha256 = \"{sha}\"")));
            }
            count += 1;
        }
        assert_eq!(count, 8);
    }
    #[test]
    fn environment_precedence_and_relative_errors() {
        let mut env = EnvironmentRoots {
            hf_hub_cache: Some("/hub".into()),
            hf_home: Some("/hf".into()),
            home: Some("/home".into()),
        };
        assert_eq!(env.hub().unwrap(), Some("/hub".into()));
        env.hf_hub_cache = Some("".into());
        assert_eq!(env.hub().unwrap(), Some("/hf/hub".into()));
        env.hf_home = None;
        assert_eq!(
            env.hub().unwrap(),
            Some("/home/.cache/huggingface/hub".into())
        );
        env.hf_hub_cache = Some("relative".into());
        assert!(env.hub().is_err());
        env.hf_hub_cache = None;
        env.home = Some("relative".into());
        assert!(env.hub().is_err());
    }
    #[test]
    // spectra-scenario: model-location / Valid snapshot blob and invalid candidates
    // spectra-scenario: model-location / Valid snapshot blob and invalid candidates / Small manifest validation
    fn exact_bytes_digest_and_revision_order() {
        let (managed, root, env) = fixture();
        candidate(&root, "a", b"abcd");
        candidate(&root, "b", b"abd");
        let valid = candidate(&root, "c", b"abc");
        candidate(&root, "d", b"abc");
        let result = resolve(&manifest(), &managed, false, &env).unwrap();
        assert_eq!(result.model.unwrap().path, valid.canonicalize().unwrap());
        assert_eq!(result.invalid_candidates.len(), 2);
        assert!(matches!(
            result.invalid_candidates[0].reason,
            InvalidReason::Size { .. }
        ));
        assert_eq!(result.invalid_candidates[1].reason, InvalidReason::Digest);
        assert!(!managed.exists());
    }
    #[test]
    fn managed_priority_and_root_errors() {
        let (managed, root, env) = fixture();
        candidate(&root, "a", b"abc");
        assert!(resolve(&manifest(), &managed, true, &env).is_err());
        std::fs::create_dir(&managed).unwrap();
        std::fs::write(managed.join(manifest().file), b"abc").unwrap();
        assert_eq!(
            resolve(&manifest(), &managed, true, &env)
                .unwrap()
                .model
                .unwrap()
                .provenance,
            Provenance::Managed
        );
        std::fs::remove_file(managed.join(manifest().file)).unwrap();
        std::fs::create_dir(managed.join(manifest().file)).unwrap();
        assert!(resolve(&manifest(), &managed, true, &env).is_err());
        let mut m = manifest();
        m.file = "../escape";
        assert!(resolve(&m, &managed, false, &env).is_err());
    }
    #[cfg(unix)]
    #[test]
    // spectra-scenario: model-location / Valid snapshot blob and invalid candidates
    fn symlink_containment_and_broken_candidates() {
        use std::os::unix::fs::symlink;
        let (managed, root, env) = fixture();
        let repo = root.join("hub/models--ggerganov--whisper.cpp");
        for rev in ["a", "b", "c", "d"] {
            std::fs::create_dir_all(repo.join("snapshots").join(rev)).unwrap();
        }
        std::fs::create_dir_all(repo.join("blobs")).unwrap();
        std::fs::write(repo.join("blobs/good"), b"abc").unwrap();
        std::fs::write(root.join("outside"), b"abc").unwrap();
        std::fs::create_dir_all(root.join("hub/other")).unwrap();
        std::fs::write(root.join("hub/other/model"), b"abc").unwrap();
        for (rev, target) in [
            ("a", root.join("outside")),
            ("b", root.join("hub/other/model")),
            ("c", repo.join("missing")),
            ("d", repo.join("blobs/good")),
        ] {
            symlink(
                target,
                repo.join("snapshots").join(rev).join(manifest().file),
            )
            .unwrap();
        }
        let result = resolve(&manifest(), &managed, false, &env).unwrap();
        assert_eq!(result.invalid_candidates.len(), 3);
        assert_eq!(
            result.model.unwrap().path,
            repo.join("blobs/good").canonicalize().unwrap()
        );
        let (managed2, root2, env2) = fixture();
        symlink(&repo, root2.join("hub/models--ggerganov--whisper.cpp")).unwrap();
        assert!(resolve(&manifest(), &managed2, false, &env2).is_err());
    }
}
