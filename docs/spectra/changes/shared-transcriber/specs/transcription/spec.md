## ADDED Requirements

### Requirement: In a window the API and the captions panel share one transcriber

In the Concat window, the API the window serves SHALL transcribe with the same whisper transcriber as the captions panel, so at most one transcription runs at a time and one model is loaded. A transcription that starts while the other side's runs SHALL fail at once with the transcriber's message "a transcription is already running - wait for it or cancel it first": an API job SHALL end `failed` with it, and the captions panel SHALL show it and stay open. A side's cancel SHALL stop only a transcription that side started: a side counts as holding the transcriber from its run's first progress report until the run returns, a cancel while it holds stops its run, and a cancel asked before that stops the run at its first progress report; a cancel from a side that does not hold the transcriber SHALL leave the other side's run going. The panels SHALL take an error as a cancellation only when it ends with " cancelled".

Evidence: concat/src/transcription.rs:87-159, concat/src/transcription.rs:179-267, concat/src/panes/captions.rs:233-241, concat/src/panes/captions.rs:606-623, concat-speech/src/lib.rs:118-123, concat/src/panes/settings.rs:858-866

#### Scenario: An agent transcribes while the panel does

- **WHEN** the captions panel is transcribing a clip and an agent starts `transcription.start` through the window's API
- **THEN** the agent's job ends `failed` with "a transcription is already running - wait for it or cancel it first", and the panel's run goes on

#### Scenario: The panel transcribes while an agent does

- **WHEN** an agent's transcription is running in the window and the person starts one in the captions panel
- **THEN** the panel shows "a transcription is already running - wait for it or cancel it first" and stays open, and the agent's job goes on

#### Scenario: A cancel stops only its own run

- **WHEN** a side that has not started a run asks to cancel while the other side's run holds the transcriber
- **THEN** the other side's run goes on; and when a side asks to cancel before its own run's first progress report, its run stops at that report

#### Scenario: What counts as cancelled

- **WHEN** a panel's run ends with "transcription cancelled", or with "a transcription is already running - wait for it or cancel it first"
- **THEN** the first is taken as a cancellation and the second is not
