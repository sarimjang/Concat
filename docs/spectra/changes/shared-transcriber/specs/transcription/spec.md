## ADDED Requirements

### Requirement: In a window the API and the captions panel share one transcriber

In the Concat window, the API the window serves SHALL transcribe with the same whisper transcriber as the captions panel, so at most one transcription runs at a time and one model is loaded. A transcription that starts while the other side's runs SHALL fail at once with the transcriber's message "a transcription is already running - wait for it or cancel it first": an API job SHALL end `failed` with it, and the captions panel SHALL show it and stay open. Each run SHALL carry a stop flag of its own, which the transcriber takes as the run's when the run begins, and a side's cancel SHALL raise only the flags of that side's runs: a cancel while its run goes stops that run at its next check, a cancel asked before the run begins stops it at its first check, and a cancel from a side whose run has ended or was refused SHALL leave the other side's run going. After the person cancels a captions panel run, the panel SHALL drop whatever that run ends with, adding no captions and showing no notice. The panels SHALL take an error as a cancellation only when it ends with " cancelled".

Evidence: concat/src/transcription.rs:88-103, concat/src/transcription.rs:128-201, concat/src/panes/captions.rs:237-244, concat/src/panes/captions.rs:246-256, concat/src/panes/captions.rs:619-629, concat-host/src/jobs.rs:79-103, concat-speech/src/transcribe.rs:846-859, concat-speech/src/lib.rs:118-123, concat/src/panes/settings.rs:858-866

#### Scenario: An agent transcribes while the panel does

- **WHEN** the captions panel is transcribing a clip and an agent starts `transcription.start` through the window's API
- **THEN** the agent's job ends `failed` with "a transcription is already running - wait for it or cancel it first", and the panel's run goes on

#### Scenario: The panel transcribes while an agent does

- **WHEN** an agent's transcription is running in the window and the person starts one in the captions panel
- **THEN** the panel shows "a transcription is already running - wait for it or cancel it first" and stays open, and the agent's job goes on

#### Scenario: A cancel stops only its own run

- **WHEN** the captions panel's run has just ended and an agent's run has taken the transcriber, and the person then presses Cancel in the panel
- **THEN** the agent's run goes on; and when a side asks to cancel before its own run begins, its run stops at its first check

#### Scenario: A cancel just before the end adds nothing

- **WHEN** the person cancels a captions panel run and the run finishes with captions anyway
- **THEN** the panel adds none of them and shows no notice

#### Scenario: What counts as cancelled

- **WHEN** a panel's run ends with "transcription cancelled", or with "a transcription is already running - wait for it or cancel it first"
- **THEN** the first is taken as a cancellation and the second is not
