## MODIFIED Requirements

### Requirement: Listing transcription models

`transcription.models` SHALL return every model of the transcription model table in table order, each with `id`, `label`, `bytes`, `englishOnly` and `installed`, together with `default`, the id a start uses when it names no model (`large-v3-turbo-q8_0`). A model SHALL count as installed when its model file is on disk; a download writes that file only once the whole file has arrived and passed its digest check, so a partial download SHALL NOT count. Listing SHALL change no model; it creates the models folder when that is missing. MCP `transcription_models` SHALL forward it.

#### Scenario: Nothing installed

- **WHEN** `transcription.models` is called on a fresh data folder
- **THEN** eight models are listed in order: `tiny.en`, `tiny`, `base.en`, `base`, `small.en`, `small`, `large-v3`, `large-v3-turbo-q8_0`; none is installed and `default` is `large-v3-turbo-q8_0`

## ADDED Requirements

### Requirement: Large v3 in the transcription model table

The transcription model table SHALL offer multilingual `large-v3` between `small` and `large-v3-turbo-q8_0`, with label `Large v3 (Multilingual)`, file `ggml-large-v3.bin`, size 3,095,033,483 bytes, and SHA-256 `64d182b440b98d5203c4f9bd541544d84c605196c4f7b845dfa11fb23594d1e2`. It SHALL use the existing model supply, digest validation and loading paths. The settings sheet SHALL rate it five stars and describe its greater memory use and slower inference than Turbo without claiming measured comparative accuracy. The captions panel SHALL offer it when installed. Registering it SHALL NOT change the API default or silently select it over an existing chosen model. Unknown model ids SHALL remain refused.

#### Scenario: A local Large v3 is installed

- **WHEN** the existing supply flow receives a complete `ggml-large-v3.bin` with the specified digest
- **THEN** installation succeeds under the configured model directory, the model is listed as installed, and the original supplied file is unchanged

#### Scenario: A wrong supplied file

- **WHEN** `large-v3` is not installed and the supply flow receives a file for it with a different digest
- **THEN** installation fails with the existing digest mismatch error and the model remains uninstalled

#### Scenario: Transcribing with installed Large v3

- **WHEN** a transcription explicitly requests installed `large-v3` with language `en` and a supported audio file containing speech
- **THEN** the normal Transcriber path loads that model and returns nonempty sourceTime segments with nonempty text; the internal segment confidence values are finite and within 0 through 1, and the public segment shape stays unchanged

#### Scenario: The existing default remains Turbo

- **WHEN** a caller starts transcription without specifying a model after Large v3 is registered
- **THEN** the selected model remains `large-v3-turbo-q8_0`
