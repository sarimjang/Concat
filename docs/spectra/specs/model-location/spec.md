# model-location Specification

## Purpose

Model locations let local speech models live in user-selected folders and allow verified whisper.cpp files to be reused read-only from a Hugging Face cache. GUI and headless operation share the same persisted location policy without relocating unrelated application data.

## Requirements

### Requirement: Speech model folders share a persisted policy

Transcription and TTS SHALL have independent optional absolute model folder settings. GUI and headless SHALL read the same versioned configuration. Missing configuration SHALL preserve existing default folders; invalid or unreadable configuration SHALL produce an actionable error rather than silently using defaults. Saving SHALL be atomic and SHALL publish new in-memory paths only after success. Selecting or resetting a folder SHALL NOT move or remove existing models or alter unrelated application directories. Other running processes SHALL retain their startup configuration until restarted.

#### Scenario: Defaults and independent selection

- **WHEN** no configuration exists and the person selects a transcription folder
- **THEN** transcription uses that folder directly, TTS keeps its default, and a newly started headless process resolves the same settings

#### Scenario: Failed save or invalid configuration

- **WHEN** saving fails or a stored path is relative or the configuration version is unknown
- **THEN** an actionable error is returned, the active configuration is not silently replaced, and no download to a fallback directory occurs


<!-- @trace
source: model-location
updated: 2026-11-24
code:
  - src/crates/concat-api/src/transcription.rs
  - src/crates/concat-host/src/models.rs
  - src/crates/concat-speech/src/chatterbox.rs
  - src/crates/concat-speech/src/lib.rs
  - src/crates/concat-speech/src/locations.rs
  - src/crates/concat-speech/src/locations/managed.rs
  - src/crates/concat-speech/src/locations/resolver.rs
  - src/crates/concat-speech/src/locations/store.rs
  - src/crates/concat-speech/src/transcribe.rs
  - src/crates/concat-speech/src/tts.rs
  - src/crates/concat/locales/ar.json
  - src/crates/concat/locales/az.json
  - src/crates/concat/locales/bn.json
  - src/crates/concat/locales/de.json
  - src/crates/concat/locales/en.json
  - src/crates/concat/locales/es.json
  - src/crates/concat/locales/fa.json
  - src/crates/concat/locales/fr.json
  - src/crates/concat/locales/he.json
  - src/crates/concat/locales/hi.json
  - src/crates/concat/locales/hr.json
  - src/crates/concat/locales/id.json
  - src/crates/concat/locales/it.json
  - src/crates/concat/locales/ja.json
  - src/crates/concat/locales/ko.json
  - src/crates/concat/locales/nl.json
  - src/crates/concat/locales/pl.json
  - src/crates/concat/locales/pt-BR.json
  - src/crates/concat/locales/ru.json
  - src/crates/concat/locales/th.json
  - src/crates/concat/locales/tr.json
  - src/crates/concat/locales/uk.json
  - src/crates/concat/locales/ur.json
  - src/crates/concat/locales/vi.json
  - src/crates/concat/locales/zh-Hans.json
  - src/crates/concat/locales/zh-TW.json
  - src/crates/concat/src/host.rs
  - src/crates/concat/src/lib.rs
  - src/crates/concat/src/panes/captions.rs
  - src/crates/concat/src/panes/settings.rs
  - src/crates/concat/src/panes/speech.rs
  - src/crates/concat/src/transcription.rs
  - src/crates/concat/ui/app.slint
  - src/crates/concat/ui/dialogs/settings.slint
-->

---
### Requirement: Verified Hugging Face models are borrowed read-only

Known whisper models SHALL resolve from the managed folder first, then from models--ggerganov--whisper.cpp/snapshots under HF_HUB_CACHE, otherwise HF_HOME/hub, otherwise HOME/.cache/huggingface/hub. Nonempty explicit relative overrides SHALL be rejected. Only exact expected byte counts and SHA-256 matches SHALL qualify. Snapshot symlinks SHALL resolve within the same repository cache under the HF root; escaped, broken or non-file candidates SHALL NOT be loaded. Borrowed models SHALL NOT be copied, deleted or overwritten. TTS SHALL NOT use this whisper cache resolver. Unusable managed roots SHALL report errors rather than redirect writes.

#### Scenario: Valid snapshot blob and invalid candidates

- **WHEN** a snapshot links to an in-repository blob with the expected bytes and digest
- **THEN** the actual file is used directly without cache writes or a copied model

##### Example: Small manifest validation

- **GIVEN** an injected known model expecting 3 bytes and SHA-256 ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad
- **WHEN** candidates contain abc, abcd, and abd respectively
- **THEN** only abc qualifies; abcd fails size and abd fails digest

#### Scenario: Borrowed deletion and escaped paths

- **WHEN** deletion targets a borrowed model or a managed mutation resolves into the HF cache or outside its managed root
- **THEN** the operation is refused and the referenced files remain unchanged


<!-- @trace
source: model-location
updated: 2026-11-24
code:
  - src/crates/concat-api/src/transcription.rs
  - src/crates/concat-host/src/models.rs
  - src/crates/concat-speech/src/chatterbox.rs
  - src/crates/concat-speech/src/lib.rs
  - src/crates/concat-speech/src/locations.rs
  - src/crates/concat-speech/src/locations/managed.rs
  - src/crates/concat-speech/src/locations/resolver.rs
  - src/crates/concat-speech/src/locations/store.rs
  - src/crates/concat-speech/src/transcribe.rs
  - src/crates/concat-speech/src/tts.rs
  - src/crates/concat/locales/ar.json
  - src/crates/concat/locales/az.json
  - src/crates/concat/locales/bn.json
  - src/crates/concat/locales/de.json
  - src/crates/concat/locales/en.json
  - src/crates/concat/locales/es.json
  - src/crates/concat/locales/fa.json
  - src/crates/concat/locales/fr.json
  - src/crates/concat/locales/he.json
  - src/crates/concat/locales/hi.json
  - src/crates/concat/locales/hr.json
  - src/crates/concat/locales/id.json
  - src/crates/concat/locales/it.json
  - src/crates/concat/locales/ja.json
  - src/crates/concat/locales/ko.json
  - src/crates/concat/locales/nl.json
  - src/crates/concat/locales/pl.json
  - src/crates/concat/locales/pt-BR.json
  - src/crates/concat/locales/ru.json
  - src/crates/concat/locales/th.json
  - src/crates/concat/locales/tr.json
  - src/crates/concat/locales/uk.json
  - src/crates/concat/locales/ur.json
  - src/crates/concat/locales/vi.json
  - src/crates/concat/locales/zh-Hans.json
  - src/crates/concat/locales/zh-TW.json
  - src/crates/concat/src/host.rs
  - src/crates/concat/src/lib.rs
  - src/crates/concat/src/panes/captions.rs
  - src/crates/concat/src/panes/settings.rs
  - src/crates/concat/src/panes/speech.rs
  - src/crates/concat/src/transcription.rs
  - src/crates/concat/ui/app.slint
  - src/crates/concat/ui/dialogs/settings.slint
-->

---
### Requirement: Model operations retain a consistent location snapshot

Location changes SHALL be rejected while any admitted speech operation, model download or deletion is active, including work admitted before its worker starts. Rejection SHALL NOT cancel that work or change persisted settings. Successful changes SHALL invalidate old-path engine caches and stale status results. An engine cached for the same model id at another path SHALL NOT be reused. A process SHALL NOT hot-reload another process's settings between download and inference.

#### Scenario: Admission races with location change

- **WHEN** an operation is admitted before a location change attempts to apply
- **THEN** the change is rejected and that operation completes using its original snapshot

#### Scenario: Same model id at a new location

- **WHEN** an idle process successfully applies another folder containing the same model id
- **THEN** its next operation resolves that folder and cannot reuse an engine or background status result from the previous location


<!-- @trace
source: model-location
updated: 2026-11-24
code:
  - src/crates/concat-api/src/transcription.rs
  - src/crates/concat-host/src/models.rs
  - src/crates/concat-speech/src/chatterbox.rs
  - src/crates/concat-speech/src/lib.rs
  - src/crates/concat-speech/src/locations.rs
  - src/crates/concat-speech/src/locations/managed.rs
  - src/crates/concat-speech/src/locations/resolver.rs
  - src/crates/concat-speech/src/locations/store.rs
  - src/crates/concat-speech/src/transcribe.rs
  - src/crates/concat-speech/src/tts.rs
  - src/crates/concat/locales/ar.json
  - src/crates/concat/locales/az.json
  - src/crates/concat/locales/bn.json
  - src/crates/concat/locales/de.json
  - src/crates/concat/locales/en.json
  - src/crates/concat/locales/es.json
  - src/crates/concat/locales/fa.json
  - src/crates/concat/locales/fr.json
  - src/crates/concat/locales/he.json
  - src/crates/concat/locales/hi.json
  - src/crates/concat/locales/hr.json
  - src/crates/concat/locales/id.json
  - src/crates/concat/locales/it.json
  - src/crates/concat/locales/ja.json
  - src/crates/concat/locales/ko.json
  - src/crates/concat/locales/nl.json
  - src/crates/concat/locales/pl.json
  - src/crates/concat/locales/pt-BR.json
  - src/crates/concat/locales/ru.json
  - src/crates/concat/locales/th.json
  - src/crates/concat/locales/tr.json
  - src/crates/concat/locales/uk.json
  - src/crates/concat/locales/ur.json
  - src/crates/concat/locales/vi.json
  - src/crates/concat/locales/zh-Hans.json
  - src/crates/concat/locales/zh-TW.json
  - src/crates/concat/src/host.rs
  - src/crates/concat/src/lib.rs
  - src/crates/concat/src/panes/captions.rs
  - src/crates/concat/src/panes/settings.rs
  - src/crates/concat/src/panes/speech.rs
  - src/crates/concat/src/transcription.rs
  - src/crates/concat/ui/app.slint
  - src/crates/concat/ui/dialogs/settings.slint
-->

---
### Requirement: Model source checks do not block the settings UI

Settings SHALL show independent folder selection and reset controls, verification progress, actionable errors and model provenance. Hashing and cache discovery SHALL run outside the UI thread. Public transcription reply shapes SHALL remain unchanged; installed status SHALL reflect the resolved available model. Borrowed rows SHALL not offer destructive deletion. Cached validation SHALL be invalidated when the underlying file identity changes. Cancelling folder selection SHALL preserve settings.

#### Scenario: Verification and replacement

- **WHEN** a cache candidate is being checked or its file identity changes after verification
- **THEN** UI interaction remains responsive and an old verification result cannot authorize the replacement file

#### Scenario: Cancel and reset

- **WHEN** folder selection is cancelled, or one category is reset to its default
- **THEN** cancellation changes nothing, reset changes only the selected category, and neither action moves or deletes models

<!-- @trace
source: model-location
updated: 2026-11-24
code:
  - src/crates/concat-api/src/transcription.rs
  - src/crates/concat-host/src/models.rs
  - src/crates/concat-speech/src/chatterbox.rs
  - src/crates/concat-speech/src/lib.rs
  - src/crates/concat-speech/src/locations.rs
  - src/crates/concat-speech/src/locations/managed.rs
  - src/crates/concat-speech/src/locations/resolver.rs
  - src/crates/concat-speech/src/locations/store.rs
  - src/crates/concat-speech/src/transcribe.rs
  - src/crates/concat-speech/src/tts.rs
  - src/crates/concat/locales/ar.json
  - src/crates/concat/locales/az.json
  - src/crates/concat/locales/bn.json
  - src/crates/concat/locales/de.json
  - src/crates/concat/locales/en.json
  - src/crates/concat/locales/es.json
  - src/crates/concat/locales/fa.json
  - src/crates/concat/locales/fr.json
  - src/crates/concat/locales/he.json
  - src/crates/concat/locales/hi.json
  - src/crates/concat/locales/hr.json
  - src/crates/concat/locales/id.json
  - src/crates/concat/locales/it.json
  - src/crates/concat/locales/ja.json
  - src/crates/concat/locales/ko.json
  - src/crates/concat/locales/nl.json
  - src/crates/concat/locales/pl.json
  - src/crates/concat/locales/pt-BR.json
  - src/crates/concat/locales/ru.json
  - src/crates/concat/locales/th.json
  - src/crates/concat/locales/tr.json
  - src/crates/concat/locales/uk.json
  - src/crates/concat/locales/ur.json
  - src/crates/concat/locales/vi.json
  - src/crates/concat/locales/zh-Hans.json
  - src/crates/concat/locales/zh-TW.json
  - src/crates/concat/src/host.rs
  - src/crates/concat/src/lib.rs
  - src/crates/concat/src/panes/captions.rs
  - src/crates/concat/src/panes/settings.rs
  - src/crates/concat/src/panes/speech.rs
  - src/crates/concat/src/transcription.rs
  - src/crates/concat/ui/app.slint
  - src/crates/concat/ui/dialogs/settings.slint
-->