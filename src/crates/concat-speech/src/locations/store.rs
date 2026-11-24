//! Cooperative, process-local operation admission. Acquire a lease BEFORE queuing
//! any speech, download, delete or TTS work and keep it until completion.
//! A read-only snapshot is NOT permission to perform an operation without a lease.
//! Future engine/verification caches must key on generation and resolved path
//! (plus model id/file identity); this module does not implement engine caches.
use super::{ModelLocations, managed::ManagedRoot, resolver::EnvironmentRoots};
use concat_host::AppDirs;
use std::sync::{Arc, Mutex};

/// Owned immutable policy view. Does not authorize model operations.
#[derive(Clone, Debug)]
pub struct StoreSnapshot {
    dirs: AppDirs,
    locations: ModelLocations,
    environment: EnvironmentRoots,
    generation: u64,
}
impl StoreSnapshot {
    /// Unchanged application directories, not rewritten model roots.
    pub fn dirs(&self) -> &AppDirs {
        &self.dirs
    }
    /// Independent category overrides.
    pub fn locations(&self) -> &ModelLocations {
        &self.locations
    }
    /// Injected environment captured at construction.
    pub fn environment(&self) -> &EnvironmentRoots {
        &self.environment
    }
    /// Process-local version; compare only with the originating store.
    pub fn generation(&self) -> u64 {
        self.generation
    }
}
struct State {
    snapshot: StoreSnapshot,
    active: usize,
}
/// Cloneable handle to a single admission/apply lock. Independent stores load once
/// at startup; they do not synchronize operations or hot-reload each other's saves.
#[derive(Clone)]
pub struct ModelStore {
    state: Arc<Mutex<State>>,
}
/// Sendable, non-cloneable admission token. Drop releases exactly one admission,
/// including error returns and unwinding. Move this token into queued workers.
pub struct OperationLease {
    state: Arc<Mutex<State>>,
    snapshot: StoreSnapshot,
}
impl OperationLease {
    /// Policy fixed at admission, valid for the entire operation.
    pub fn snapshot(&self) -> &StoreSnapshot {
        &self.snapshot
    }
}
impl Drop for OperationLease {
    fn drop(&mut self) {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        state.active -= 1;
    }
}
impl ModelStore {
    /// Read configuration once; never consult process environment or discover models.
    pub fn new(dirs: AppDirs, environment: EnvironmentRoots) -> Result<Self, String> {
        let locations = ModelLocations::load(&dirs)?;
        Ok(Self {
            state: Arc::new(Mutex::new(State {
                snapshot: StoreSnapshot {
                    dirs,
                    locations,
                    environment,
                    generation: 0,
                },
                active: 0,
            })),
        })
    }
    /// Read-only view, not an operation admission.
    pub fn snapshot(&self) -> StoreSnapshot {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .snapshot
            .clone()
    }
    /// Admit any model operation before scheduling it. Shares the Apply lock.
    pub fn admit(&self) -> Result<OperationLease, String> {
        let mut state = self.state.lock().map_err(|_| "model store lock poisoned")?;
        state.active = state
            .active
            .checked_add(1)
            .ok_or("operation count exhausted")?;
        Ok(OperationLease {
            state: self.state.clone(),
            snapshot: state.snapshot.clone(),
        })
    }
    /// Validate both roots and atomically save before publishing a new generation.
    /// Busy means retry after ALL admitted work finishes; no work is cancelled.
    pub fn apply(&self, locations: ModelLocations) -> Result<u64, String> {
        let mut state = self.state.lock().map_err(|_| "model store lock poisoned")?;
        if state.active != 0 {
            return Err("model operations busy; retry after completion".into());
        }
        let next = state
            .snapshot
            .generation
            .checked_add(1)
            .ok_or("generation exhausted")?;
        for (root, explicit) in [
            (
                locations.transcription_root(&state.snapshot.dirs)?,
                locations.transcription.is_some(),
            ),
            (
                locations.tts_root(&state.snapshot.dirs)?,
                locations.tts.is_some(),
            ),
        ] {
            ManagedRoot::new(root, explicit, state.snapshot.environment.clone()).boundary()?;
        }
        locations.save(&state.snapshot.dirs)?;
        state.snapshot.locations = locations;
        state.snapshot.generation = next;
        Ok(next)
    }
    /// Reject stale worker results. Call at serialized UI publication, not before
    /// queuing publication: this check alone does not lock a later side effect.
    pub fn is_current(&self, generation: u64) -> bool {
        self.state
            .lock()
            .map(|s| s.snapshot.generation == generation)
            .unwrap_or(false)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, sync::mpsc, thread};
    fn fixture() -> (AppDirs, EnvironmentRoots) {
        static NEXT: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(0);
        let root = std::env::temp_dir().join(format!(
            "concat-store-{}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos(),
            NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        fs::create_dir(&root).unwrap();
        (
            AppDirs {
                config: root.join("config"),
                data: root.join("data"),
            },
            EnvironmentRoots {
                hf_hub_cache: Some(root.join("hub").into_os_string()),
                ..Default::default()
            },
        )
    }
    fn chosen(dirs: &AppDirs) -> ModelLocations {
        let root = dirs.data.join("chosen");
        fs::create_dir_all(&root).unwrap();
        ModelLocations {
            transcription: Some(root),
            tts: None,
        }
    }
    #[test]
    fn invalid_roots_and_hf_overlap_rejected_before_save() {
        let (dirs, env) = fixture();
        let store = ModelStore::new(dirs.clone(), env.clone()).unwrap();
        let hub = std::path::PathBuf::from(env.hf_hub_cache.unwrap());
        fs::create_dir(&hub).unwrap();
        for root in [
            dirs.data.join("absent"),
            "relative".into(),
            hub.clone(),
            hub.join("child"),
            hub.parent().unwrap().to_path_buf(),
        ] {
            for tts in [false, true] {
                let mut policy = ModelLocations::default();
                if tts {
                    policy.tts = Some(root.clone());
                } else {
                    policy.transcription = Some(root.clone());
                }
                assert!(store.apply(policy).is_err(), "accepted {root:?}");
                assert_eq!(store.snapshot().generation(), 0);
                assert!(!dirs.config.exists());
            }
        }
        assert_eq!(store.apply(ModelLocations::default()).unwrap(), 1);
        assert!(!dirs.data.exists());
    }
    #[test]
    // spectra-scenario: model-location / Admission races with location change
    fn admission_wins_and_queued_lease_blocks_before_worker_start() {
        let (dirs, env) = fixture();
        let store = ModelStore::new(dirs.clone(), env).unwrap();
        let lease = store.admit().unwrap();
        let (start, wait) = mpsc::channel();
        let (done, received) = mpsc::channel();
        let worker = thread::spawn(move || {
            wait.recv().unwrap();
            assert_eq!(lease.snapshot().generation(), 0);
            drop(lease);
            done.send(()).unwrap();
        });
        assert!(
            store
                .clone()
                .apply(chosen(&dirs))
                .unwrap_err()
                .contains("busy")
        );
        assert!(!dirs.config.exists());
        start.send(()).unwrap();
        received.recv().unwrap();
        worker.join().unwrap();
        assert_eq!(store.apply(chosen(&dirs)).unwrap(), 1);
    }
    #[test]
    // spectra-scenario: model-location / Same model id at a new location
    fn apply_wins_next_admission_gets_new_snapshot_and_stale_results_fail() {
        let (dirs, env) = fixture();
        let store = ModelStore::new(dirs.clone(), env).unwrap();
        let old = store.snapshot();
        let policy = chosen(&dirs);
        let (done, wait) = mpsc::channel();
        let other = store.clone();
        let p = policy.clone();
        let worker = thread::spawn(move || {
            other.apply(p).unwrap();
            done.send(()).unwrap();
        });
        wait.recv().unwrap();
        let lease = store.admit().unwrap();
        worker.join().unwrap();
        assert_eq!(lease.snapshot().locations(), &policy);
        assert_eq!(lease.snapshot().dirs().data, dirs.data);
        assert_eq!(lease.snapshot().generation(), 1);
        assert!(!store.is_current(old.generation()));
        assert!(store.is_current(1));
    }
    #[test]
    fn drop_releases_on_error_unwind_and_only_after_all_leases() {
        let (dirs, env) = fixture();
        let store = ModelStore::new(dirs, env).unwrap();
        let held = store.admit().unwrap();
        let fail = || -> Result<(), String> {
            let _lease = store.admit()?;
            Err("worker error".into())
        };
        assert!(fail().is_err());
        assert!(
            std::panic::catch_unwind(|| {
                let _lease = store.admit().unwrap();
                panic!("worker panic");
            })
            .is_err()
        );
        assert!(store.apply(ModelLocations::default()).is_err());
        drop(held);
        assert_eq!(store.apply(ModelLocations::default()).unwrap(), 1);
    }
    #[test]
    // spectra-scenario: model-location / Failed save or invalid configuration
    fn save_failure_preserves_snapshot_and_generation() {
        let (dirs, env) = fixture();
        let store = ModelStore::new(dirs.clone(), env).unwrap();
        store.apply(ModelLocations::default()).unwrap();
        // Controlled failure: config parent is a regular file, never chmod.
        fs::rename(&dirs.config, dirs.config.with_extension("saved")).unwrap();
        fs::write(&dirs.config, b"blocker").unwrap();
        assert!(store.apply(chosen(&dirs)).is_err());
        assert_eq!(store.snapshot().generation(), 1);
        assert_eq!(store.snapshot().locations(), &ModelLocations::default());
        assert_eq!(
            fs::read(dirs.config.with_extension("saved").join(super::super::FILE)).unwrap(),
            b"{\n  \"version\": 1,\n  \"transcription\": null,\n  \"tts\": null\n}"
        );
    }
    #[test]
    fn separate_store_retains_startup_policy_until_reopen() {
        let (dirs, env) = fixture();
        let first = ModelStore::new(dirs.clone(), env.clone()).unwrap();
        let second = ModelStore::new(dirs.clone(), env.clone()).unwrap();
        let policy = chosen(&dirs);
        first.apply(policy.clone()).unwrap();
        assert_eq!(
            second.admit().unwrap().snapshot().locations(),
            &ModelLocations::default()
        );
        assert_eq!(
            ModelStore::new(dirs, env).unwrap().snapshot().locations(),
            &policy
        );
    }
    #[test]
    fn generation_overflow_and_count_overflow_fail_closed() {
        let (dirs, env) = fixture();
        let store = ModelStore::new(dirs.clone(), env).unwrap();
        store.state.lock().unwrap().snapshot.generation = u64::MAX;
        assert!(store.apply(ModelLocations::default()).is_err());
        assert!(!dirs.config.exists());
        store.state.lock().unwrap().active = usize::MAX;
        assert!(store.admit().is_err());
        assert_eq!(store.snapshot().generation(), u64::MAX);
    }
}
