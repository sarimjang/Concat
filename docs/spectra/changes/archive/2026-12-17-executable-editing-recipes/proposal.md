## Why

E0 能判斷是否值得加快，卻不能回答這個建置能否保留等待過程、如何驗片。RC1 讓兩份素材共用同版配方，讓 S4a 看得見候選、拒絕原因及能力缺口，不再為每支影片另寫腳本。

## What Changes

- 以本次限制及同一出現位置的 S1 觀測取得 E0 當前建議，查詢可用的原生命令和選用模組版本。
- 依版本化宣告展開保留等待與變速候選，另驗證靜態聚焦的能力描述。回報前置、禁用、參數、允許替代、成本與驗片要求。
- 缺測、版本衝突、撤回、循環或超限不交付部分計畫。必要隱私保護未解一律停止。

## Owns

- `editing-recipes`

## References

- `editing-rules`、`video-evidence`、`editing-profiles`、`clip-timing`；選用 `creation-modules`、`module-authoring`，無 M1 時不宣稱可用。

## Non-goals

不替 E2 決定最佳倍率，不做 C1 身份推論、不建第二套元件登錄或渲染器、不載入腳本。不存取素材、執行命令、改專案或授權發布。不解凍 M0–M5；實際聚焦交由 X1，套用只歸 S4b。

## Capabilities

### New Capabilities

- `editing-recipes`: 依證據與可用能力展開可重播的候選並解釋拒絕。

### Modified Capabilities

無。

## Impact

新增 src/crates/concat-project/src/editing_recipes.rs 與 src/crates/concat-project/src/editing_recipes/tests.rs，由 src/crates/concat-project/src/lib.rs 匯出。僅 Rust 程式庫，不改命令、文件格式、API、MCP 或依賴。
