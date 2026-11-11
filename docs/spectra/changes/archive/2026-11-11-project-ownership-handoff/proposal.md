## Problem

當同一個 Concat 視窗內的 API 占用專案時，使用者從「最近的專案」開啟它只看到固定錯誤，無法知道是誰占用、從何時開始，也無法安全接手。另一方面，輸出工作的 cutout／stabilize 事前分析在釋放專案後仍可繼續；視窗重開同一專案會建立另一份分析 registry，兩份 registry 可能同時寫同一個 mask／motion 快取，造成部分格子靜默缺少去背或穩定化。

## Root Cause

專案占用資訊在三層之間流失：`concat.lock` 已寫入 pid、role、started time，但 `Owner` 不讀 started time，`Refusal::Here` 只帶 holder 類型，Studio 又把 holder 丟掉並只回固定 toast。現有 `OpenProjects::release` 也沒有「由視窗要求 API 儲存並釋放」的明確 handoff 操作。

快取方面，視窗與每個 API 各自持有 `Cutouts`／`Stabilizers` registry；registry 內的 `SingleFlight` 只約束單一實例。mask PNG 直接覆寫正式檔，motion 寫入者共用同一個 `motion.part`，磁碟上沒有能跨 registry／跨行程協調同一 cache key 的鎖與完成協定。

## Proposed Solution

- 讓占用資訊完整傳遞到 UI：同一行程與跨行程的 refusal 都提供 holder role、pid（有則顯示）與開始時間（有則顯示）。
- Studio 在使用者選取被嵌入式 API 占用的專案時顯示可理解的占用說明與「接手」動作。接手在工作執行緒要求 API 先儲存、關閉 session、釋放 `OpenProjects` claim；成功後 Studio 再 claim 並開啟。儲存或釋放失敗時維持原 holder，不開啟第二份 session。
- 另一個獨立行程占用時只顯示 owner 資訊與關閉該行程的指引，不提供強制奪鎖。
- 為 vision cache 建立跨 registry／跨行程的寫入協定：同一 cache key 的分析 writer 先取得磁碟鎖；第二個 writer 等待或在完成結果出現後重讀，不重複同寫。
- mask 先寫每個 writer 唯一的暫存檔，完成後 atomic rename 成正式 PNG；讀者只讀正式檔。motion 也使用唯一暫存檔，並在鎖內重新讀取最新正式內容、合併、atomic rename，避免 lost update 與共用 `.part`。
- 對原本單一 writer 的 cache layout、mask lookup、輸出畫面與 stabilization correction 保持相容。

## Non-Goals (optional)

- 不允許強制奪取另一個仍存活行程的 OS lock。
- 不改 `export.run` 的 snapshot 或 release 決策。
- 不新增唯讀開啟模式。
- 不改 cutout 模型、mask 語意、stabilization 演算法或 cache key 格式。
- 不處理 Enhance、Reverse、Frames 等其他快取的通用鎖框架。

## Success Criteria

- 視窗嘗試開啟嵌入式 API 占用的專案時，畫面顯示 holder 與開始時間，使用者可按「接手」。
- 接手成功前 API 的未儲存編輯會先保存；接手後 API 收到 released／not-open 結果，視窗成為唯一 holder，專案內容沒有遺失。
- API 儲存、關閉或釋放失敗時，視窗不 claim 專案，API 仍是 holder，錯誤可見。
- 跨行程 holder 顯示 pid／role／開始時間，但沒有強制接手按鈕。
- 同行程雙 registry 與兩個行程同時分析同一 cutout／stabilize cache 的整合測試，不會讀到 partial mask、不會共用 motion partial、不會遺失任何已完成的 motion 範圍。
- writer 中途終止後，不完整暫存檔不會被讀者當成正式結果；下一個 writer 可以完成該 cache。
- 既有 project ownership、export、cutout、stabilize、golden 與 verify-concat journeys 維持通過。

## Impact

- Affected specs: `project-ownership`, `vision-analysis`
- Affected code:
  - Modified: `src/crates/concat-host/src/lock.rs`, `src/crates/concat-api/src/lib.rs`, `src/crates/concat-api/src/message.rs`, `src/crates/concat-server/src/hub.rs`, `src/crates/concat/src/studio/project_files.rs`, `src/crates/concat/src/studio.rs`, `src/crates/concat/src/panes/start.rs`, `src/crates/concat/locales/`, `src/crates/concat-vision/src/store.rs`, `src/crates/concat-vision/src/stabilize/store.rs`, `src/crates/concat-host/src/cutout.rs`, `src/crates/concat-host/src/stabilize.rs`
  - New: integration journeys or test helpers under `.claude/skills/verify-concat/features/journeys/` and the relevant crate test modules
  - Removed: none
