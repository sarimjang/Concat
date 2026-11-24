## Why

固定 KEY_EPSILON=0.002 是片段長度比例，長片上會把相距數秒的關鍵影格視為同一個，妨礙精細動畫與後續遮罩追蹤。使用者已選半幀時間門檻，保留原本 clipFraction 儲存而不遷移文件。

## What Changes

- ClipKey 與效果 ParamKey 的同鍵判定、替換、清除、鄰鍵查詢與 GUI 編輯統一使用 timeline FPS 的半幀時間，再按片段時長換算為 clipFraction。
- 保持 rational FPS 精度；rewindow 使用變更前的時長，merge 使用目的片段的時長，不混用不同時間單位。
- 舊檔讀取／保存保留合法 key 的 at 與順序整理語意，不因新門檻壓掉密集 key；核對既有 legacy mask key 升級路徑。
- 公開 set/clear key 指令與 MCP 參數不變；不再讓 GUI 與命令端各自猜固定比例容差。
- 補上實機驗收發現的 GUI 導航精度：原始 f64 key 時間持續傳到播放頭、屬性評估與預覽，時間碼不再經過 f32 秒數來回換算。

## Owns

keyframes：ClipKey／ParamKey 的 keyEpsilon、相關編輯與讀寫相容。

## References

clip-timing：片段 duration、timeline FPS 與既有 trim/split/merge/speed 語意。
effect-layers：沿用效果參數 key 與所屬片段，不改圖層渲染。
preview-rendering：沿用既有 FrameSpec 的 f64 timelineTime，不改尺寸、排程或輸出格式。

## Non-goals

改 at 儲存單位、專案版本或資料遷移；SpeedPoint 的 epsilon；hold/step 插值；變更速度曲線語意；自動加追蹤 key；公開 API/schema 增參數；無關重構。沿用本輪同步豁免，不 commit／push。

## Capabilities

### New Capabilities

無。

### Modified Capabilities

- `keyframes`：以半幀時間取代固定比例容差，同步 GUI／指令／裁剪與保存契約。

## Impact

- src/crates/concat-project/src/model.rs：key 查詢與編輯、rewindow/absorb context。
- src/crates/concat-project/src/commands/properties.rs、src/crates/concat-project/src/commands/clips.rs、src/crates/concat-project/src/commands/chapter_overlay.rs：從所屬 timeline 取得 FPS 與正確前後 duration，維持既有剪輯規則。
- src/crates/concat-project/src/editor.rs、src/crates/concat-project/src/doc.rs：檢查／測試密集 key 讀寫與既有 legacy mask 升級，不改文件版本。
- src/crates/concat/src/studio.rs、src/crates/concat/src/studio/keyframes.rs、src/crates/concat/src/studio/chains.rs 與 inspector/stage/menus 的相關 key 呼叫點：傳遞同一容差，保留舊互動與效果行為。
- src/crates/concat/src/lib.rs、src/crates/concat/ui/editor.slint、src/crates/concat/ui/timeline/model.slint 及 keyframe/ruler 元件：內部 callback 攜帶可回查原始 f64 key 的識別，不把繪圖 f32 當作資料身份；不改 RPC/schema。
- src/crates/concat/src/studio/monitor.rs、src/crates/concat/src/panes/monitor.rs、src/crates/concat/src/source.rs、src/crates/concat/src/format.rs 與預覽時間碼 UI：權威播放頭／跳轉／預覽使用 f64，只有畫面位置在 Slint 邊界轉 f32；時間碼使用精確時間或整數 frame count 格式化，避免先除再乘幀率的截斷。
- 相關 crate 測試與隔離引擎 journey：10,000秒片段相鄰一幀、半幀邊界、rational FPS、undo、保存重開。
