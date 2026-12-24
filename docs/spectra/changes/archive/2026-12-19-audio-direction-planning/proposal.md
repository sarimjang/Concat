## Why

S1 能標示語音，Q1 能量測成品音量，AU1 日後能產生音樂素材，但還沒有一個能力把這些整理成「語音優先、音樂避讓、音效對時」的可審閱混音候選，並在資料不足時誠實回報未量測。

## What Changes

- 新增唯讀 `mix-proposals`：依語音區間提出音樂 ducking（增益、attack／release、最小增益）、音效時機與淡化、分類候選（配樂、操作聲、環境聲、音效）。
- 語音只保護、不避讓；任一聲道未知即標覆蓋不完整，不從弱瞬態推語音。
- LUFS 與真峰值引用 Q1 的實際量測；沒有報告即標未量測，不以靜音或零補值。
- 拒絕未授權音樂、壓到人聲、單軌假裝可分離、超出音量區間或峰值的提案。
- 只輸出候選、理由與限制，不套用。

## Non-goals

不改 Q1 量測或門檻；不合成或改音色（AU1）；不改 MCP／API 熱點、時間映射或幀格；不新增依賴；不宣稱聽感或觀眾理解。

## Owns

- `mix-proposals`

## References

- `editing-rules`、`video-evidence`、`render-diagnostics`、`sound-layers`、`editing-strategies`。

## Capabilities

### New Capabilities

- `mix-proposals`: 以語音優先與可引用量測提出混音候選，並明確拒絕不安全或不完整的提案。

### Modified Capabilities

無。

## Impact

新增 `src/crates/concat-project/src/mix_proposals.rs` 與 `mix_proposals/tests.rs`；`src/crates/concat-project/src/lib.rs` 僅追加模組匯出。純 Rust、本機唯讀，無新依賴、無對外 API／MCP／專案格式異動。
