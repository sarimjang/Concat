## Context

S1 指出觀測在哪裡，不能由安靜推斷觀眾困惑。S0 區分本次受眾與創作者限制；E0 已有保護等待的規則。

## Goals / Non-Goals

**Goals:** 同一教學畫面用不同證據得出可反駁的解釋，指回原版觀測，未測不猜。

**Non-Goals:** 不做像素辨識、改剪、刪除、跨平台推論或偏好記憶。

## Decisions

### 借用觀測，不接受呼叫端自行填入時間結論

以版本、出現、tick、目標識別及 S0 播放尺寸核對 S1 實際 span，直接借用其 timelineTime 和 output-frame，不複製換算服務。外加同一觀測的測量紀錄：字高與指定下限、辨讀結果、觀察者是否注意、同時強調數、陌生觀眾是否缺前置資訊。每次查一個問題，允許同一 tick 多次獨立查詢。證據只代表這次觀察；不接受模型結論或社群總數作定位依據。

### 等待交回現行規則

只有已證實非必要的連續 Running 達本次指定秒數，且 E0 允許加快，才提保留過程的節奏比較。必要、未知或命中保護時列理由而非刪除。S1 不完整、敏感或版本不符保守棄答。首次成果以 S1 明示且前面沒有另一首次成果為準，不能由腳本推算。

## Implementation Contract

In scope：src/crates/concat-project/src/social_diagnostics.rs、src/crates/concat-project/src/social_diagnostics/tests.rs 與 src/crates/concat-project/src/lib.rs 的單行匯出。Out of scope：時間軸、帳號、外部 API、資料格式。純 Rust、無新依賴。`diagnose` 回傳有原始 span、輸入、問題、替代方案、理由、反例與不確定性之報告，或具體棄答原因；記載診斷及 E0 版本。E0 只判節奏，其他只提人審假設。變更判定語意需升版。

## Verification Plan

固定合成教學片、獨立人工指定答案，記錄誤報、漏報、棄答；測 32 秒定位、五種不同原因、保護與缺測。隔離離線定向及 core/project 全測、fmt、Clippy -D warnings、覆蓋和獨立唯讀審查。

## Risks / Trade-offs

目標及補充量測需上游核實，同鍵不保證觀測真實；單一樣本不能證明普遍理解。要求整份索引完整會增加棄答，但不以猜測填補空白。
