## Context

S1 的 `channel_speech: Vec<Option<bool>>` 能標示語音，缺聲道不得當無聲；Q1 的 `sound` 模組能量測 LUFS 與真峰值，`listening_reviewed` 永遠另列；AU1 擁有配樂素材，E6 只安排與避讓。本機沒有獨立音樂／人聲分軌時，不得假裝能分離。

## Goals / Non-Goals

**Goals:** 語音優先的 ducking 候選、音效時機、分類與理由；引用實際量測；資料不足時回未量測；拒絕不安全或不完整的提案。

**Non-Goals:** 不改 Q1 量測或門檻、不合成音樂、不改音色、不改 MCP／API、時間映射或幀格、不新增依賴、不套用候選、不宣稱聽感。

## Decisions

1. **語音只保護**：以 S1 判定語音；任一 related channel 未知即標覆蓋不完整。ducking、壓縮或增益不得套在語音聲部；違者整案拒絕。
2. **只 duck 獨立音樂聲部**：提案含增益、attack、release、最小增益與淡化；只有單一混合軌時回 `Limited::MixedTrack`，不 duck。
3. **音效對事件**：對可見操作或事件對齊起點，附淡入淡出與尾段；分類為配樂、操作聲、環境聲、音效，各保留來源、時間域與信心。
4. **量測引用而非重算**：LUFS 區間與 dBTP 上限來自本次計畫；實際值引用 Q1 報告。缺報告即 `Unmeasured`，不以靜音或零補。
5. **拒絕優先**：未授權音樂、無音訊證據、超出音量或峰值、壓到人聲 → 拒絕並說明。
6. **只出候選**：不得套用、不得寫時間軸。
7. **決定性**：固定排序，同輸入相等；量測或證據版本改變即重算。

## Implementation Contract

只新增 `concat-project` 模組與匯出；不改熱點語意、不新增 MCP／API。不得 `unsafe`、`allow` 或新依賴。

## Risks / Trade-offs

- 全混音無法分離，duck 會改變整體音量與峰值；以量測與拒絕處理。
- 同步誤差、壓縮與 clipping、音樂權利、語音可理解性只能人聽。
- 單一範例不證明普遍。

## Migration Plan

純加法，無格式遷移；移除模組即回舊行為。

## Open Questions

- 最小增益與 attack／release 是否由使用者或風格提供？本版由呼叫端宣告，不自設隱藏常數。
