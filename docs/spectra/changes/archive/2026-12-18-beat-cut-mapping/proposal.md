## Why

B1 已能找出拍點與強弱，S1 能提供來源與可見性，E2 能產生剪點候選，但三者的證據還沒有變成「這一刀可以落在哪個拍點、何時只提示不剪」的可審閱規則。B2 要把拍點接成剪點與動態提示，並在不確定時保持原節奏。

## What Changes

- 新增唯讀 `beat-cuts`：只映射實際出現的音源拍點，經 S1 span 與既有時間映射定位。
- 弱拍降權，需連續多拍或人工確認；無拍、靜音、映射失敗、節奏不穩時不加提示。
- 與語音、禁剪區、唯一操作或成果閱讀衝突時只提示、不剪。
- 輸出拍點證據、候選剪點與提示，不移動端點、不選倍率、不套用。
- 不改 B1 偵測規則、E2 veto、幀格或時間映射。

## Non-goals

不改 B1 演算法或門檻；不改 E2 候選與 veto；不寫時間軸；不渲染；不新增 MCP／API 工具；不新增依賴；不把來源域週期當時間軸週期；不判斷觀眾喜好或成效。

## Owns

- `beat-cuts`

## References

- `beat-maps`、`video-evidence`、`fine-cut-candidates`、`editing-strategies`。

## Capabilities

### New Capabilities

- `beat-cuts`: 把已偵測、已定位的拍點轉成可審閱的剪點候選與保守的動態提示。

### Modified Capabilities

無。

## Impact

新增 `src/crates/concat-project/src/beat_cuts.rs` 與 `beat_cuts/tests.rs`；`src/crates/concat-project/src/lib.rs` 僅追加模組匯出。純 Rust、本機唯讀，無新依賴、無對外 API／MCP／專案格式異動。
