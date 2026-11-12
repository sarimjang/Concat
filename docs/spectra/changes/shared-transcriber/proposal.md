## Why

視窗模式下，API 的轉錄（agent 用 `transcription.start`）另建一個 whisper 轉錄器，不和字幕面板共用（concat-jfk）。結果是 agent 轉錄和使用者在字幕面板轉錄可以同時跑：模型各載一份（large-v3-turbo 約 1.6 GB），搶 CPU/GPU，播放會卡。當時不共用，是因為字幕面板把任何含 "cancel" 的錯誤當成「使用者取消」，會靜默關掉面板；而「已經有轉錄在跑 - 請等它或先取消」這句也含 cancel。

## What Changes

- 視窗模式下，API 的轉錄器改用視窗的同一個 `Transcriber`。一次只有一個轉錄在跑，模型只載一份。後到的一方立刻失敗，訊息是既有的「a transcription is already running - wait for it or cancel it first」：API 的 job 狀態為 `failed` 帶這句；字幕面板顯示這句，不再靜默關閉。
- 取消只停自己的：每次轉錄帶一個自己的停止旗標，轉錄器開始時就認它（`SingleFlight::begin_with`、`Transcriber::transcribe_until`）；取消只舉起自己那一方的旗標。API 的 `transcription.cancel` 不會停掉字幕面板的轉錄，字幕面板的「取消」也不會停掉 agent 的，即使自己的轉錄剛結束、對方剛開始。開始前就取消的，在第一次檢查時停下。字幕面板取消後，那次轉錄的結果一律丟棄（不加字幕、不跳通知）。（review 後由「第一個進度回報才算拿到」改為每次轉錄自己的旗標，堵住轉錄剛結束時的空隙。）
- 字幕面板與語音面板判斷「是被取消」改為比對結尾的 " cancelled"，不再找任何含 cancel 的字（同型問題一併修）。

## Non-Goals

- 排隊等候：後到的一方仍是失敗，不排隊。
- `concat --mcp headless` 的轉錄器（沒有視窗，本來就只有一個）。
- 字幕面板的其他行為。

## Owns

- `transcription`：只限 ADDED requirement「In a window the API and the captions panel share one transcriber」（BOUNDARIES b 表 ②）。

## References

- 無。

## Capabilities

### New Capabilities

（無）

### Modified Capabilities

- `transcription`：新增視窗模式共用轉錄器的 requirement。

## Impact

- 程式：src/crates/concat/src/transcription.rs（`window_transcriber` 收共用的轉錄器、`Turn`）、src/crates/concat/src/panes/settings.rs（傳入 `studio.host.transcriber`）、src/crates/concat/src/panes/captions.rs 與 src/crates/concat/src/panes/speech.rs（取消判斷、只取消自己的）、src/crates/concat-speech/src/lib.rs（`is_cancelled`）、src/crates/concat-speech/src/transcribe.rs（`transcribe_until`）、src/crates/concat-host/src/jobs.rs（`SingleFlight::begin_with`，只新增）。
- 規格：docs/spectra/specs/transcription/spec.md。
- GUI：只改字幕面板的取消判斷與「已在跑」的訊息顯示。
