**驗收順序（Supersedes：逐項全案零缺漏後才能開工下一項）**：依使用者核准，1.1 至 5.1 仍依原順序逐項 TDD；`after` 以前項實作已通過定向測試為開工條件，不以提前勾選為條件。每步保留先失敗再通過的證據。各項要求的全案覆蓋零缺漏於本案全部功能完成後統一驗收；完整測試、審查及 `spectra coverage video-evidence-index --json` 確認 `missing = 0` 後，才按原順序整批勾選。任一未通過均不勾選。

## 1. 核心索引（最小可用）

- [x] 1.1 建立 `video-evidence` 模組：`TickRange` 為半開區間，`VideoEvidenceIndex::new(version, expected)`、`push`（含版本、非空 occurrence、有效時間及一致聲道檢查；空區間、越界、重疊回 `IndexError` 且索引不變）、`coverage_gaps`、`is_complete`（需 `expected > 0`、`0..expected` 連續無缺口、每段 speech 已知），並在 `src/crates/concat-project/src/lib.rs` 註冊 `pub mod video_evidence;`。先寫紅測 `coverage_completes_only_without_gaps`、`gap_stays_unknown`、`overlapping_or_out_of_range_refused`，標 `// spectra-scenario: video-evidence / Consecutive sampled spans complete the index`、`/ A gap stays unknown`、`/ Overlapping or out-of-range spans are refused`，並用 Example 表三列（expected 6 配 `[0,2)+[4,6)` → gaps `[2,4)`、complete false；expected 4 配 `[0,4)` → 無 gap、true；expected 4 配一段 speech 未知 → 無 gap、false）各寫一個同值測試；確認紅後再最小實作。對應 requirement `The evidence index is bound to one version and an explicit tick range`；設計依「以有序半開 span 清單取代逐幀布林陣列」。驗證：`cargo test --locked --offline -p concat-project video_evidence` 全綠，`spectra coverage video-evidence-index --json` 無 missing。

## 2. 版本與結構錯誤

- [x] 2.1 [after: 1.1] `merge` 採 all-or-nothing：版本不同回 `VersionMismatch { expected, found }` 且兩份索引都保留原 span，並逐項覆測 Invalid observation does not poison coverage 的拒絕清單與 expected 不符；被拒絕的 `push`／`merge` 不得部分寫入。先寫紅測 `merge_refuses_a_different_version_atomically`、`refused_push_leaves_index_unchanged`，標 `// spectra-scenario: video-evidence / A different version is never merged`、`/ Overlapping or out-of-range spans are refused`；確認紅後實作。對應 requirement `The evidence index is bound to one version and an explicit tick range`；設計依「版本與覆蓋分開判定，風險旗標不因缺測抹去」。驗證：`cargo test --locked --offline -p concat-project video_evidence` 全綠，`spectra coverage video-evidence-index --json` 無 missing。

## 3. 獨立旗標摘要

- [x] 3.1 [after: 2.1] 用 A late result coexists with a channel gap 驗證逐聲道、弱瞬態、更新、刻意停頓、逐字稿和 UI 位置引用，`summary` 以聯集保留旗標（consent 收回後仍 true、first_result 出現一次即留、sensitive 保留、無聲操作的 action 保留），`running` 僅在 complete 且全段 running 時為 true，`speech: None` 既不當靜音也不當語音且使索引不完整；旗標不互相推論（只有 action 時 reading 為 false）。先寫紅測 `temporary_consent_survives_withdrawal`、`first_result_survives_later_screen`、`silent_action_is_kept_without_speech`、`running_needs_complete_coverage`、`missing_speech_is_unknown_not_silence`、`sensitive_position_is_marked`、`flags_are_not_inferred_from_each_other`，標對應 `// spectra-scenario: video-evidence / ...`；確認紅後實作。對應 requirement `Signal flags are kept independently` 與 `The index only consumes observations`；設計依「只接觀測，不新增偵測」。驗證：`cargo test --locked --offline -p concat-project video_evidence` 全綠，`spectra coverage video-evidence-index --json` 無 missing。

## 4. 同源多位置查詢

- [x] 4.1 [after: 3.1] `positions_of(media)` 回傳同一 media 的全部 timeline 位置，升冪、不合併、不去重（例如 `[2.0,4.0)` 與 `[10.0,11.5)` 兩段都保留）；`spans_at(tick)` 在覆蓋內回傳該 span、在缺口回傳空。先寫紅測 `reused_source_reports_each_position`、`spans_at_is_empty_outside_coverage`，標 `// spectra-scenario: video-evidence / Reused source reports each position`；確認紅後實作。對應 requirement `One source reports every position`；設計依「同源多位置不合併為單一區間」。驗證：`cargo test --locked --offline -p concat-project video_evidence` 全綠，`spectra coverage video-evidence-index --json` 無 missing。

## 5. 可見性查驗

- [x] 5.1 [after: 4.1] `classify_visibility(timeline_time, frame_rect, occluded)` 依序回 `Unknown`（無 source→timeline 答案）、`Cropped`（`media_to_frame` 回 None）、`Occluded`、`Visible`，變速另列；真實引擎比較左裁四分之一與無裁切兩種目標結果；測試只呼叫既有 `source_map` 與 `mask_rect`，不手寫時間或幾何換算。先寫紅測 `occlusion_keeps_flags`、`explicit_crop_removes_target`（1440x1080 素材置入 1920x1080 輸出）、`curved_speed_round_trip`（`source_time_at` 與 `timeline_time_of` 往返在微秒內）、`held_clip_is_unknown`，標對應 `// spectra-scenario: video-evidence / ...`；確認紅後實作。對應 requirement `Visibility is classified through the existing maps`；設計依「可見性與時間換算只委派 source_map 與 mask_rect」。純函式庫無 GUI 驗收；驗證：`cargo test --locked --offline -p concat-project video_evidence` 全綠，`spectra coverage video-evidence-index --json` 無 missing。
