## Context

CaptionsMsg::Finished 接到 Segment，但 caption_clip 只把文字、時間與樣式交給 AddTextClip；SRT 與腳本共用此 helper。Clip 由 serde 與 doc 的整理流程保存。Command::MatchClip 已有 serde(skip) 的視窗內部命令先例。沿用 Glyph.warning、Theme 的 muted 前景與 Tip，不另設設計系統。

## Goals / Non-Goals

In scope：新 GUI 轉錄字幕的來源信心保存、文字有效性判斷、時間軸與 inspector 的相同提示，以及存檔／重開／undo 回歸測試。
Out of scope：公開 TranscriptSegment、API 轉錄產生的字幕回填、網路下載、校準、批次人工確認按鈕、改字幕內容、輸出疊加警告、跨檔重構。

## Decisions

### 保存來源資料而非暫存警示布林

Clip 增加可選 caption_confidence，wire 名稱 captionConfidence，包含 text（建立時修剪後的文字）、minTokenP 與 noSpeechP。只在有效 Text clip 保存；兩個機率必須有限且位於 0..=1，否則整理時移除。無資料的舊專案不新增此欄位。比起僅存 bool，保存數值可讓之後改門檻不需重新轉錄；比起視窗 HashMap，可跨存檔與 undo 保留。不放入 TextStyle，避免儲存字型外觀時混入字幕來源。

### 只新增視窗內部字幕建立命令

新增 serde(skip) 的 AddTranscribedCaption，接受現有文字片段放置所需欄位與信心資料，透過既有 AddTextClip 路徑建立後依 Outcome.created_id 附上資料，保持同一個 undo 動作。不修改既有 AddTextClip 的公開參數。schema 測試確認內部命令不出現在 wire schema 且 JSON 無法呼叫。不得重新實作 lane 選擇、時間映射或批次交易。

### 單一暫定判斷與原文比對

Clip 提供一個共用 needs_caption_review 判斷：Text、資料有效、當前文字與來源 text 完全相同、minTokenP < 0.4，四者同時成立才顯示。0.4 是暫定產品規則，非量測結果；noSpeechP 保留但不參與本版分類。文字改動後不使用舊信心；undo 回復原文後再次顯示。純外觀或時間調整不改結果。複製／分割保留來源；MatchClip 為完整片段複製路徑，必須沿用其整體複製語意，連同來源信心一起複製。單純套用外觀不帶入來源信心，目標內容變更仍經原文比對抑制提示。

此項依使用者同意修正，取代先前把 MatchClip 誤當外觀貼上而要求保留目標資料的未實作指示；沒有已完成工作被撤銷。

### 兩個表面共用提示

publish 的 ClipData 與 selected 的 SelectedClipData 增加 review 布林，均來自共用判斷。時間軸使用現有 warning glyph 及 theme token，tooltip 為「建議人工檢查：語音辨識信心較低，不代表字幕一定錯誤」。inspector 顯示相同語意並可鍵盤讀取的文字；未選取或多選沿用現有空白狀態。短片段不足容納圖示時裁切／隱藏圖示，不覆蓋 trim handles；inspector 仍顯示。圖示不攔截選取、拖曳、裁切，不改 export/render。

## Implementation Contract

1. 新增 CaptionConfidence 的可選保存與共用判斷；0、0.3999 提示，0.4、1 不提示；缺資料、NaN、Infinity、越界、非 Text、文字不一致均不提示。只在信心資料無效時清除該資料，不丟棄整個有效片段。
2. AddTranscribedCaption 沿用 AddTextClip 的落點及樣式語意，GUI Finished 逐段傳入修剪後文字與兩個機率；空白／不相交段落維持不建立片段。SRT、腳本與普通標題保持無資料。公開 TranscriptSegment 與既有 AddTextClip JSON/schema 不變。
3. doc round-trip 保留資料；舊文件不需版本遷移；缺欄位正常讀取。分割／複製、移動／改外觀、編輯文字與 undo、MatchClip 完整複製與單純外觀調整有回歸案例。UI 資料的兩個布林須同值。
4. 翻譯沿用專案資源與 fallback 規則；提示非錯誤宣告、非依色彩唯一表達、非阻擋訊息。隔離視窗驗證兩處同時顯示／不顯示、短片段與選取拖曳不被攔截；無法執行則明記未驗證，不宣告視覺驗收。
5. tests/build 從 src、scratch HOME、真實 CARGO_HOME、nice -n 19、--offline --locked、-j 4，禁止對外連線；workspace 測試允許 loopback。模型與音訊不需要新下載，使用合成 Segment 與純資料案例驗證門檻。先新增失敗測試，再實作。

## Risks / Trade-offs

- 暫定門檻可能誤報或漏報 → 明示建議複聽，不宣稱模型間可比或已校準。
- 舊字幕沒有信心 → 不顯示提示，不推測其品質。
- 舊版本重新儲存可能丟棄未知 metadata → 不更改文件版本，註記相容性限制。
- GUI 驗證需專案隔離工具 → 實作前讀 verify-concat skill；不啟動真實資料視窗。

## Migration Plan

可選欄位採 serde default 與 skip_serializing_if，舊專案讀取不變；不回填。移除此功能時資料被忽略，不改字幕內容與時間。

## Open Questions

沒有待決功能選項。UI 專用設計 skill 缺 PRODUCT.md；若使用其視覺工作流程，須先完成其設定確認，不可藉此擴張本 change 為整體重設計。
