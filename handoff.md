# Handoff · Concat Agent-native Creative Engine

2026-12-23 · main controller session · 繁中

## 這是什麼專案

Concat 是一個 Rust＋Slint 的影片剪輯器。目標是把它發展成 **Agent-native Creative Engine**：代理用專業創作語言（CLS）指揮，Concat 負責確定性計算、編排、渲染、驗片。

核心原則：

- 觀察與意圖分型分權。
- 缺證據就說未知，不補零。
- 先候選、再核准、最後套用。
- 不削弱門檻或斷言。

## 現在的位置

| 項目 | 狀態 |
|---|---|
| 主規格 | 63/63 valid（`docs/spectra/specs/`） |
| M0 `shared-document-authority` | 已歸檔（2026-12-22） |
| M1 `creation-module-kernel` | 已歸檔（2026-12-22） |
| M2 `composition-visual-runtime` | **active、5/16**：1.1–1.4、1.7 已勾選；2.2 曾勾選，因 GPU 當機時會把錯的畫面當成功回傳而取消（見「接下來建議」第 1 點）；剩 1.5–1.6、第 2 組、第 3 組 |
| M3～M5 | Parked |
| 主樹測試 | `concat-core` 114、`concat-project` 1137（開 `schema` 為 1138）、`concat-api` 157＋2、`concat-mcp` 98＋7、doctest 13 passed（2026-12-23，`main7a-*.log`）；`concat-render` 132（1 ignored）、`concat-export` 47（1 ignored）、`concat-host` 366（5 ignored），在 src 內容相同的開發樹跑（`slice7a-fix-core-render.log`、`slice7a-fix-host.log`） |
| Git | 未提交、未推送；只有本機檢查點 |

## 可回滾檢查點

最近的：

| ref | 內容 |
|---|---|
| `refs/checkpoints/main-2026-12-23p` | 主樹：23o＋拆小繪圖工作的最終規則（只改文件，程式與 23m 相同）。**回復主樹用這個** |
| `refs/checkpoints/main-2026-12-23o` | 主樹：23n＋GPU 工作量新規則與進度更正（只改文件） |
| `refs/checkpoints/m2-slice7b1-wip-2026-12-23` | 開發樹 Concat-m2：7B-1 與拆小繪圖工作，未驗收、GPU 未跑 |
| `refs/checkpoints/main-2026-12-23n` | 主樹：23m＋圖片規格（`picture-output-v1.md` §9）與核准紀錄更正（只改文件） |
| `refs/checkpoints/main-2026-12-23m` | 主樹：23l＋切片 7A（第一批畫面）與 `to` 參數型別修正，測試全過 |
| `refs/checkpoints/main-2026-12-23l` | 主樹：23k＋畫面輸出規格 `picture-output-v1.md`（只改文件，程式與 23k 相同） |
| `refs/checkpoints/main-2026-12-23k` | 主樹：23j＋參數清單補齊、畫面輸出改為先做（決定 19–20），測試全過 |
| `refs/checkpoints/main-2026-12-23j` | 主樹：23i＋補齊證據的測試、任務 1.1–1.4 與 1.7 勾選，測試全過 |
| `refs/checkpoints/main-2026-12-23i` | 主樹：第 1–6B 片＋切片 R＋LLM 說明補強，測試全過 |
| `refs/checkpoints/m2-slice6b-wip` | 第 6B 片最後兩輪修正前的開發樹 |
| `refs/checkpoints/main-2026-12-23h` | 主樹：第 1–6A 片＋切片 R（引用權限），測試全過 |
| `refs/checkpoints/main-2026-12-23g` | 主樹：第 1–6A 片程式＋6B 與引用權限的已審查規格 |
| `refs/checkpoints/main-2026-12-23f` | 主樹：第 1–5B 片程式＋6A、6B、引用權限三份已審查規格 |
| `refs/checkpoints/main-2026-12-23e` | 主樹：第 1–5B 片程式＋第 6A 片規格草稿 |
| `refs/checkpoints/main-2026-12-23d` | 第 5B 片併入前的主樹 |
| `refs/checkpoints/m2-slice5b-wip-2026-12-23` | 第 5B 片驗收時的開發樹 |
| `refs/checkpoints/main-2026-12-23c` | 第 5A 片併入前的主樹 |
| `refs/checkpoints/m2-slice5a-wip-2026-12-23` | 第 5A 片最後兩輪修正前的開發樹 |
| `refs/checkpoints/main-2026-12-23b` | 第 4 片併入前的主樹 |
| `refs/checkpoints/main-2026-12-23` | 第 3 片併入前的主樹 |
| `refs/checkpoints/m2-slice3-wip-2026-12-23` | 第 3 片複驗前的開發樹；內容已隨 23b 併入 |
| `refs/checkpoints/main-2026-12-22c` | 第 2 片剛併入主樹時 |
| `refs/checkpoints/main-2026-12-22b` | 第 1 片；「畫布」型別加入前的指紋比對基準 |
| `refs/checkpoints/main-2026-12-22` | M0／M1 歸檔＋M2 純求值層 |

更早的用 `git for-each-ref refs/checkpoints` 列出。檢查點不含 `.gemini/`、`src-mcp-trim/` 與 build 產物。

取用方式：`git show <ref>:<path>`；必要時 `git restore --source=<ref> --worktree -- .`。

## 工作樹

保留：

```text
Concat            main（主整合處）
Concat-engine     plan/concat-engine
Concat-analysis   plan/concat-analysis
Concat-social     plan/concat-social
```

`Concat-m2`（feat/concat-m2）是目前的開發樹：程式先在這裡寫並驗收，再逐檔併入主樹。規格只改主樹。另外還有二十多棵舊工作樹沒有移除，`git worktree list` 可看。

## 這次 session 完成的能力

已歸檔並交接（各案 `handoff.log` 在 `~/.local/state/concat-*logs/`）：

CL1、durable-project-save、S4a、S4b、B2、VC1、E9、DS1、E6、E14、C1、AU1、Q2、D1、RV1、E12、E8、BC1、P8、P10、U3、S7、P9、S5b，以及 M0、M1。

主規格集中在：

```text
docs/spectra/specs/
docs/spectra/changes/archive/
```

不要在這裡重貼規格內容，直接讀上述路徑。

## M2 的現況

做法：每片先寫失敗的測試，再實作，然後由沒參與的 agent 驗收，通過才併入主樹並存檢查點。

| 片 | 內容 | 狀態 |
|---|---|---|
| 1 | 求值層修正、JSON 浮點數讀回、身分跳脫 | 已併入主樹 |
| 2 | 時間與比率型別移到 concat-core、wire 物件、2332 真實矩陣、Dec128 等距規則 | 已併入主樹 |
| 3 | 「畫布」參數（surfaceRef）、scalar.mulAdd、picture.place、compound.repeat、composite.list | 已併入主樹（複驗七條全過） |
| 4 | timedCall@2、source.video@3、Envelope2 | 已併入主樹（規格項目複驗通過；三個錯誤訊息的小問題移到 5A） |
| 5A | phase.module、scalar.curve@2、phase.stagger、visibility.window@2、picture.opacity、static-required、逐 kind schema、錯誤訊息 | 已併入主樹（獨立驗收加三輪複驗；最後兩個文字瑕疵由主控修正後，重跑驗收者的 44,119 個錯例確認） |
| 5B | picture.shapeMask、effect.motionBlur、source.image、text.basic | 已併入主樹（獨立驗收無 FAIL；驗收後補的 `pixel` 與測試只由主控看過差異，列入 6A 驗收範圍） |
| 6A | 取樣 context、取樣點、逐 sample 求值、等速影片時間、presentation evidence（任務 1.3） | 已併入主樹（獨立驗收 12 項全 PASS，約 5.2 萬格與獨立參考計算 0 差異）；3 個低嚴重度改善併入切片 R |
| 6B | clock 終點修正、誤差界、inverse 誤差（任務 1.4） | 已併入主樹：獨立驗收三輪，前兩輪抓到的問題（子層填滿父層時無法回推、等速路徑變慢、巢狀回推的誤差沒有上限）都已修正並複驗通過；曲線之下的取樣成本約為先前 2–9 倍，已接受並記在 `sample-evaluation-v1.md` §8.8 |
| 說明 | 給 LLM 看的創作模組說明（`concat-17t`） | 9 點全部補齊並併入主樹；前 8 點經獨立驗收逐句核對。第 9 點（`module_author` 的參數清單改由操作定義產生，縮短重複說明騰空間）經獨立補驗，抓到 `to` 的型別漏列物件，已修正並改用手寫對照表測試 |
| 7A | 矩形、組合、位置、透明度、顯示區間的 GPU 繪圖（任務 2.2，`concat-core/src/picture.rs`、`concat-project/src/visual_runtime/draw.rs`、`concat-render/src/pictures.rs`） | 已併入主樹：獨立驗收 PASS（約 230 萬像素與另寫的參考比對，最大誤差 1.85e-3）；8 個小建議由主控處理後重跑測試，未再送審。**驗收後發現缺口**：GPU 當機時可能回傳錯的畫面而不報錯，任務 2.2 因此未完成。盲測 A＋B 已畫成圖片（`~/.local/state/concat-m2-logs/show-7a/`） |
| R | 6A 小修＋引用權限（任務 1.7，`concat-y94`） | 已併入主樹：獨立驗收 8 項 PASS、安全審查 PASS；併入前主控改了幾句錯誤訊息，由安全審查者看過（最後補的一句「重新發布不會改變誰能讀」依其建議加入，未再送審）。盲測 A＋B 通過（960 格與題目另算的答案 0 錯誤），`concat-y94` 已關閉 |
| 之後 | wide source trace、contained transport、linkedTransportV2（1.5–1.6） | 未開始 |

重要文件：

```text
docs/spectra/changes/composition-visual-runtime/   （tasks、design 決定 1–9、node-wire-v1、short-main-wide-time-v1 §9）
docs/spectra/families/modular-creation/amendments/A-20261222-surface-parameter.md
~/.local/state/concat-m2-logs/   （測試 log、audit-2026-12-22/、critic-2026-12-22/）
```

進度細節在 Beads `concat-q6z`。

**引用權限（`concat-y94`）**：依 user 選的選項 1 實作完成。自己發布的模組可以直接引用，新模組的可讀對象不能比原模組更廣，別人的不能引用。已知限制（複製、搶先發布、資源不分使用者）記於 `concat-8v1`，開放給 Owner 以外的人之前要處理。目前沒有等待 user 回覆的事項。

盲測（2026-12-23）：沒看過程式的 agent 只用 MCP 說明，第一次就做對單層的三卡進場；引用該模組的第二題因上述缺口做不出來。

User 已決定（2026-12-22）：

- M2 繼續做；不做歷史 pure-time-v1 evaluator；追加「畫布」參數型別。
- 核准小型、固定、一分鐘內跑完的數字比對直接在 host 執行，範圍限 M2，紀錄在 `tasks.md` 最後一節。原始碼變異與 fuzz 仍須經 `mutsafe`。

合併前要列給 user 看的技術決定：`design.md`「Apply 階段決定」與 `node-wire-v1.md`。

注意：

- 本機測試用 Homebrew rustc 1.100.1，這是專案的設計（README：本機用自己的工具鏈）。CI 用 `.github/ci-rust.toml` 固定的 1.93.1，提交前還沒用該版本驗證過。主樹刪除 `src/rust-toolchain.toml` 是這項改動的一部分，不要還原；`Concat-m2` 仍留著舊檔，併入時略過。
- **GPU 測試暫停中**：2026-12-23 22:34 第 7 次當機，當時單一像素讀取數在 129² 以內，所以那條限制不夠；而且 wgpu 仍回報完成，renderer 的編號檢查沒抓到，回傳了錯的畫面（主樹的 7A 也有這個缺口，但目前沒有對外入口會用到）。改法見 `picture-output-v1.md` §7 與 design 決定 25。在新限制做好且 user 同意之前，不要執行 `concat-render` 的測試；之後一次只跑一個（`--test-threads=1`）。不得為了重現而故意觸發。
- MCP 工具說明總量 139,965 bytes，門檻 140,000；再加工具文字前要先縮短現有的，或請 user 決定門檻。
- 磁碟約剩 17 GB（2026-12-23 經 user 同意清掉主樹 `src/target/debug` 16.9 GB，主樹下次測試要完整重編；`sherpa-onnx-prebuilt` 保留）。低於 6 GB 就停。`concat-m0-target` 有兩個 Concat 程式在用，不要刪。

## 未完成／BLOCKED

1. GPU／host renderer 實際像素 parity。
2. shape-mask／motion-blur wrapper 執行。
3. export adapter 與 owner journey。
4. 真 decoder PTS／stream origin／B-frame、font／image／video leaf adapters。
5. PNG artifact commit／TTL／ACL、MCP 接線。
6. legacy transport 分支、TOUCH extension、完整 linkedTransportV2 雙政策重建與 goldens。
7. wide trace 向量的其餘案例。
8. `modules::capabilities()` 維持 `evaluation=false`；執行能力在任務 3.2 併入 discovery（design 決定 5）。

## 接下來建議

1. 先修 GPU 當機與偵測（上方「GPU 測試暫停中」）：限制每個 pass 的讀取數已寫好，在 Concat-m2，不需 GPU 的測試全過（`slice7b1p-*.log`），**還沒在 GPU 上跑過**。user 同意後依序跑：`concat-render` 第 22 列的測試、render 完整測試（`--test-threads=1`）、api／mcp／export／host，每次跑完看 `/Library/Logs/DiagnosticReports/gpuEvent-*` 有沒有增加（到 2026-12-23 為 7 份）。修補 `wgpu-hal` 也等 user 決定。
   接著 7B 圖片：**7B-1**（像素進繪圖流程）已寫完，在 Concat-m2，未驗收、未併入，存於 `refs/checkpoints/m2-slice7b1-wip-2026-12-23`；**7B-2**（解碼）等 user 同意 `concat-host` 直接使用 `zune-jpeg`、`moxcms`（都已在 lock 檔）。規格在 `picture-output-v1.md` §9。
   另一件待 user 確認：驗收時在測試的複本上改錯期望值（不改受測程式），能不能直接在 host 跑。確認前不再做，見 tasks.md 核准紀錄的「更正」。
2. 之後依序 7C 文字、7D 影片、7E 遮罩與模糊（決定 21），再做 2.4–2.5、第 3 組；1.5–1.6 在 3.4 之前（決定 19）。
3. 提交前用 CI 的 Rust 1.93.1 跑一次 clippy：本機 1.100.1 對既有檔案（如 `gpu.rs`、`captions.rs`、`mask_track.rs`）有警告，尚未確認 CI 版是否也有。
4. M2 完成後再開 M3。M3 恢復時先處理 `design.md` 漂移登記 K11。

## 環境與建置配方

主樹建置（測試）：

```bash
cd "/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src"
export HOME=/Users/slc_javi/.local/state/concat-save-home
export USERPROFILE=$HOME CFFIXED_USER_HOME=$HOME
export TMPDIR=/Users/slc_javi/.local/state/concat-save-tmp
export CARGO_HOME=/Users/slc_javi/.cargo
export CARGO_NET_OFFLINE=true CARGO_PROFILE_TEST_DEBUG=0 CARGO_PROFILE_DEV_DEBUG=0
export ORT_LIB_LOCATION=/Users/slc_javi/.local/state/concat-workspace-test.5KYnwyWh/ort
export ORT_PREFER_DYNAMIC_LINK=1 ORT_SKIP_DOWNLOAD=1
export DYLD_FALLBACK_LIBRARY_PATH="$ORT_LIB_LOCATION:/opt/homebrew/lib:/usr/local/lib:/usr/lib"
export FFMPEG_DIR=/opt/homebrew/opt/ffmpeg
mkdir -p target/debug/build/{deps,examples}
cargo test --offline --locked -j 3 -p concat-project
```

注意：

- `target/debug/build/{deps,examples}` 必須存在，否則 `ort-sys` build script 會失敗。
- hermetic 子程序測試需要 binary 有 ORT rpath；主樹的 `concat-api/build.rs` 與 `concat/build.rs` 已處理。
- 完整 Workspace 測試的既有 Clippy 警告不是本次造成；以 `--no-deps` 檢查自己的檔案。

## 工具與代理

- Herdr：`hc send <t> "..."`、`hc wait <t>`（每次工具呼叫最多一次，不輪詢）。
- 常駐 Session `t1gr`、`t1gs`（concat-analysis）、`t1gq`（concat-social）都已結束（2026-12-23 用 `hc ls` 確認）；對應的工作樹還在。
- 代理模型：`opencode-go/muse-ember-1.1`（新代理）；常駐 Session 原為 `subq-savant-1.4-free`。
- 曾多次遇到 `hc send` 的 invalid UTF-8 參數錯誤；解法是把 brief 寫成 UTF-8 檔，再 `hc send <t> "$(cat file)"`。
- `hc get` 的 error 狀態不可靠：代理可能仍在寫入同一工作樹。接手前先確認工作樹檔案是否仍在變動。

## 任務追蹤

- Beads：`bd`（本機 Dolt 資料庫）。`bd ready` 看可做項目。
- Spectra：`spectra` 管理 `docs/spectra` 的 change／spec。
- 不要把 Markdown TODO 當成追蹤來源；本文件只是交接摘要。

## 敏感資訊

本文件不含 API key、token、密碼或個人資料。Threads／Firecrawl 等憑證只在各自的私有設定中，不在 repo。

## Suggested skills

下一個 session 建議依需要載入：

- `spectra-apply`：續做 M2 變更與任務。
- `spectra-verify`：驗證完成度與 coverage。
- `tdd`：每個切片先紅後綠。
- `codebase-design`：設計 render／host／mcp 切片的模組邊界。
- `subagents`／`orchestration`：多 worker 平行時使用。
- `herdr-app`：操作 `hc`／Session。
- `evaluate-decisions`：決定 M2 要先做哪個切片、或是否 Parked。
- `handoff`：下次交接時重新整理本文件。
