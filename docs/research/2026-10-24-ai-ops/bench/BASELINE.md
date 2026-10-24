# Export 效能基線（bd concat-egy.1.1）與 thread_count 修正後（concat-egy.1.2）

量測日期 2026-10-24，**未改任何原始碼**。腳本：`export-bench.py`（同目錄）。

## 環境

| 項目 | 值 |
| --- | --- |
| HEAD | `402c2220ca869ab8db5d92be073707546ee0f965`（branch `fix/w0-export-threads-lock`） |
| 二進位 | `cargo build --profile quick -j 4 -p concat` → 複製為 scratchpad `bench/concat-baseline` |
| `concat --version` | `concat 0.2.8` |
| 機器 | Mac17,9 · Apple M5 Pro · `hw.ncpu` 15（5 P + 10 E）· 48 GB · macOS 27.0 |
| 驅動方式 | verify-concat helper，`concat --mcp headless`，scratch HOME，引擎 `nice -n 19` |
| 匯出設定 | 1920×1080 · 30 fps · H.264 · 預設 preset（medium）· 預設 crf 20（`export_start` 不帶 preset/crf） |

**Profile 警告**：`quick` profile 讓 `concat` UI crate 停在 opt-level 0，media/export/render crates 有最佳化。匯出熱路徑在後者，但與 release / 安裝版仍非同一建置。

## 基線結果（concat-egy.1.1，修正前）

| Case | 來源 | 牆鐘 (s) | 幀數 | fps | 引擎平均 CPU% | ps 峰值 CPU% | 最大執行緒 | 1 分鐘 load（跑前） |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| synthetic（正式） | `long1080.mp4`：60 s testsrc2 1080p30 h264 + 440 Hz aac | 21.32 | 1800 | **84.45** | 479.9 | 609.1 | 82 | 7.31 |
| realistic（正式） | 錄影 180 s，in-point 600 s，+ pixelate effect layer 45–135 s | 60.40 | 5400 | **89.41** | 259.0 | 363.4 | 81 | 10.27 |
| synthetic（試跑 1） | 同上 | 24.37 | 1800 | 73.87 | 432.1 | 557.8 | 82 | 8.31 |
| synthetic（試跑 2，lint 後複驗） | 同上 | 33.56 | 1800 | 53.63 | 326.7 | 414.3 | 82 | 11.01 |
| realistic（試跑 1） | 同上 | 61.39 | 5400 | 87.96 | 255.5 | 382.0 | 81 | 11.91 |

- 牆鐘 = `export_start` 送出 → `export_wait` 回報 `done` 的 MCP transcript 時間差；幀數 = ffprobe `-count_packets`（引擎回報 frame/total 相同）。
- 平均 CPU% = 該時間窗內引擎累計 CPU 秒數（`ps -o time`，每秒取樣、線性內插）÷ 牆鐘；100% = 一個核心。
- 輸出兩個 case 皆為 1920×1080 h264 High + aac，時長 60.0 / 180.0 s。
- 證據：每次 run 的 `<CONCAT_VERIFY_ROOT>/bench-<case>-<stamp>/evidence/`（transcript、每步 JSON、`export-*.png`）。realistic 的 `export-22.5s.png`（layer 外，清晰）與 `export-90s.png`（layer 內，馬賽克）證明 pixelate 有算進匯出。

## 與假設不符（交給下一個 task 判斷，這裡不推因）

1. **x264 並非單執行緒。** 兩個 case 輸出的 x264 SEI 皆為 `threads=22 lookahead_threads=3 sliced_threads=0`；引擎 CPU 260–480%。22 = ⌊1.5 × 15⌋，符合 x264 自動執行緒公式。**已驗證（concat-egy.1.2）**：對連結的 FFmpeg 9.0.2 呼叫 `avcodec_alloc_context3(libx264)` 得 `thread_count=0`（libx264 自己的 codec defaults 是 auto），`ffmpeg-the-third` 的 `Context::new_with_codec` 正是呼叫 `avcodec_alloc_context3(codec)`；libx265 / libsvtav1 / VideoToolbox 則是 1。
2. **無法重現 18–22 fps / ~115% CPU。** 本機 headless 路徑在相同解析度、預設 preset 下為 84–89 fps。可能差異來源（本量測無法區分）：(a) 安裝版 / release 建置 vs 本 checkout quick 建置；(b) 視窗匯出路徑 vs `--mcp headless`；(c) 2.8 h 長度、更多 clip / 效果、檔案深處的解碼行為。
3. **來源不是 VP9。** ffprobe：`av1` 1920×1080 30/1 + `opus`，長 10230.58 s。
4. **`hardware: true` 仍輸出 x264**（`concat-export/src/lib.rs:1662` 附近的 `EncodeOptions`）；本量測不推論是否曾嘗試 VideoToolbox。

## 可重現性警告

- 量測期間機器 1 分鐘 load 7–12（其他 session 在編譯），引擎又是 `nice -n 19`；同一 synthetic case 三次為 53.6 / 73.9 / 84.5 fps（差 ~37%）。這些數字是「受干擾下的下限」，不是穩定基線；比較前後版本時請在同一負載下交替跑、各跑多次。
- `long1080.mp4` 在 fixtures 已存在，本次沿用（probe：60 s h264 1080p30 + aac）；不存在時腳本會用 README「重現 spike 2.3」同一條 ffmpeg 指令產生。
- pixelate 的 effect id 寫死為 `concat.pixelate`，由 journey 第 2 步 `effects_list` 的 contains 檢查確認存在。
- 來源錄影原地讀取（`CONCAT_MCP_ROOTS` 只限制寫入），未複製進 repo。

## 重跑

```bash
# 1. 建置並保存基線二進位（scratch 不會長存，重跑前需重建）
cd "/Users/slc_javi/My Projects/app_develop/repo-study/Concat/src" && nice -n 19 cargo build --profile quick -j 4 -p concat
S="/private/tmp/claude-501/-Users-slc-javi-My-Projects-app-develop-repo-study-Concat/2f7ef1a7-8cb4-4570-991d-e31207bdd46a/scratchpad"
mkdir -p "$S/bench" && cp target/quick/concat "$S/bench/concat-baseline"

# 2. 兩個 case（~1.5 分鐘）
cd "/Users/slc_javi/My Projects/app_develop/repo-study/Concat"
python3 docs/research/2026-10-24-ai-ops/bench/export-bench.py --bin "$S/bench/concat-baseline" --out "$S/bench/baseline.json"
# 選項：--case synthetic|realistic|all  --seconds 180  --in-point 600  --source FILE  --root DIR
```

修正後比較：同指令換 `--bin <新二進位>`、`--out` 換檔名。

## 修正後（concat-egy.1.2：`threads == 0` 也寫入 `thread_count = 0`）

量測 2026-10-24 20:55–21:07，同機器、同 fixture、同腳本；`concat-fix` = 本變更的 `quick` 建置，`concat-baseline` = 上方基線二進位。兩者交替跑，各兩次；跑前 1 分鐘 load 9–24（其他 session 在編譯）。

### H.264（libx264，預設匯出路徑）

| Run | 二進位 | synthetic fps（CPU%） | realistic fps（CPU%） | 跑前 load（syn / real） |
| --- | --- | --- | --- | --- |
| 1 | baseline | 61.59（371.9） | 76.35（230.6） | 11.30 / 16.11 |
| 1 | fix | 84.55（486.5） | 96.36（260.6） | 14.94 / 13.79 |
| 2 | baseline | 89.93（508.8） | 90.64（260.7） | 11.34 / 10.96 |
| 2 | fix | 77.99（454.0） | 74.18（239.1） | 10.18 / 10.68 |

- 平均：synthetic baseline 75.8 vs fix 81.3；realistic baseline 83.5 vs fix 85.3 —— 落在基線已知的 ~37% 雜訊帶內，**無可歸因的差異**。
- 兩個二進位輸出的 x264 SEI 都是 `threads=22 lookahead_threads=3 sliced_threads=0`。
- realistic 的 `export-22.5s.png` / `export-90s.png`：fix（`bench-realistic-20261024-205727`、`-210010`）與原始基線（`-204130`）**逐位元組相同**，PSNR = inf。x264 拿到的參數與修正前完全一樣。
- 結論：對 H.264 匯出，本修正是 no-op；concat-egy.1.2 的「x264 單執行緒」前提不成立（見上方第 1 點）。

### HEVC（libx265，`CONCAT_HARDWARE_ENCODE=0` 讓 VideoToolbox 退出）

synthetic case，腳本為 scratch 內 `export-bench.py` 的複本，只把 `codec` 改成 `hevc`（repo 內腳本未改）。

| Run | 二進位 | fps | 平均 CPU% | ps 峰值 CPU% | 跑前 load |
| --- | --- | --- | --- | --- | --- |
| 1 | baseline | 23.24 | 370.7 | 434.9 | 9.20 |
| 1 | fix | 28.22 | 499.2 | 722.7 | 9.26 |
| 2 | baseline | 21.18 | 354.6 | 426.3 | 24.19 |
| 2 | fix | 31.91 | 560.5 | 729.3 | 13.45 |

- 平均 22.2 → 30.1 fps（+35%），CPU 363% → 530%。run 2 的 baseline 跑前 load 較高，保守看 run 1：+21%。
- 修正前 libx265 的 context 以 `thread_count=1` 開啟（libavcodec 預設），修正後為 0。
- 輸出檔未保留 encoder 名稱；「走 libx265」是依 `CONCAT_HARDWARE_ENCODE=0` 把 `hevc_videotoolbox` 濾掉後、macOS HEVC 清單只剩 libx265 推得（`encode.rs` `VideoCodec::encoders`）。

## 上游 971ad1d9 同步後

量測 2026-10-24 21:55–22:12，同機器、同腳本、同 fixture / 來源錄影。分支 `fix/w0-export-threads-lock` rebase 到 `origin/main` 971ad1d9 後的 HEAD `925cd005`。

### 三個二進位

| 名稱 | 來源 | 建置 |
| --- | --- | --- |
| `concat-fix` | 舊基準（merge-base `1d04d147`，2026-10-22）+ concat-egy.1.2 | `quick` |
| `concat-upstream` | HEAD `925cd005`（含上游 #457 系列：39ebb75e、bac31a3f、1dac19b7、93c18b72 等） | `quick`，複製為 scratchpad `bench2/concat-upstream` |
| installed | `/Applications/Concat.app/Contents/MacOS/concat`，mtime 2026-10-19，`CFBundleVersion 0.2.8`，無內嵌 commit | release（安裝版） |

三者 `--version` 都是 `concat 0.2.8`。installed 走 helper `--bin`，另起一個 scratch HOME 的 `--mcp headless` 行程，不碰使用者視窗。

### H.264 匯出（fix / upstream 交替各兩次，installed 只跑 realistic 一次）

| Run | 二進位 | synthetic fps（CPU%） | realistic fps（CPU%） | 跑前 1 分鐘 load（syn / real） |
| --- | --- | --- | --- | --- |
| 1 | fix | 77.92（445.4） | 79.12（242.4） | 11.99 / 14.27 |
| 1 | upstream | 73.18（431.2） | 88.74（262.4） | 11.58 / 11.13 |
| 2 | fix | 87.59（502.8） | 77.47（232.3） | 10.60 / 10.77 |
| 2 | upstream | 70.23（418.2） | 78.00（248.1） | 13.47 / 15.93 |
| 1 | **installed** | — | **88.41（261.9）** | — / 18.00 |

- 平均：synthetic fix 82.8 vs upstream 71.7；realistic fix 78.3 vs upstream 83.4。方向互相矛盾、皆在已知 ~37% 雜訊帶內（load 10.6–18），**上游同步對匯出吞吐無可歸因的差異**。
- 每一輸出的 x264 SEI 皆 `threads=22 lookahead_threads=3`；引擎最大執行緒 81–83；ps 峰值 CPU 364–601%。
- 每組跑前 `uptime`（3 個 load）：fix-1 11.99 15.18 13.48 · upstream-1 11.58 14.34 13.33 · fix-2 10.60 13.37 13.06 · upstream-2 13.47 13.74 13.24 · installed-1 18.00 16.24 14.33。
- 報告：scratchpad `bench2/{fix,upstream}-{1,2}.json`、`bench2/installed-1.json`；證據 `verify-evidence/bench-{synthetic,realistic}-20261024-*`：fix `215542`/`215606`、`215842`/`215904`；upstream `215715`/`215741`、`220015`/`220041`；installed `bench-realistic-20261024-220152`。

### 輸出畫面比對

**bench 抽格（realistic `export-22.5s.png` / `export-90s.png`）**：fix、installed、原始基線（`-204130`）三者逐位元組相同；upstream 與它們不同，但差異極小（全畫面平均差 0.383 / 0.007 灰階，無位移）。這兩個時間點對應來源 frame 18675 / 20700，k ≡ 0 (mod 3)，毫秒時間戳正好整除，39ebb75e 不改它們的選格；剩下的微差是別的幀變了之後 x264 rate control 連帶的再量化，不是換格。synthetic（h264 mp4 來源）`export-30s.png` 兩者相同。

**專門的換格驗證**：來源 30 fps CFR、WebM `time_base 1/1000`，frame N 的戳記 = round(N/30 s, ms)：N≡0 精確、N≡1 往前捨、N≡2 往後進（晚 0.33 ms）。舊碼 `pts <= target` 只會在 N≡2 的那一格誤判、拿到前一格。bench 段大多是靜止投影片（相鄰格差 ≤0.02），一格位移看不出來，所以另做 3 s 匯出（in-point 648 s，內含兩個硬切：648.533 s = N≡1、649.867 s = N≡2），兩個 quick 二進位各一次（`verify-evidence/framepos-{fix,upstream}/evidence/pos.mp4`），把每個輸出格對來源 k−1/k/k+1 求平均絕對差：

| 輸出格 k | 來源戳記 | fix 選到 | upstream 選到 |
| --- | --- | --- | --- |
| 15（切點前） | 648.500 | 切前畫面 ✓ | 切前畫面 ✓ |
| 16（N≡1 切點） | 648.533 | **切後（k）✓** | **切後（k）✓** |
| 55（切點前） | 649.833 | 切前 ✓ | 切前 ✓ |
| 56（N≡2 切點） | 649.867 | **切前畫面（k−1，晚一格；與來源 k 差 69.8）** | **切後（k）✓（差 0.28）** |

（靜止段的 k 與 k±1 差值同為 0.1–0.4，無法分辨，不列為證據。）結果完全符合 39ebb75e「each frame in its place, not the one before」：舊碼在晚戳記的格上輸出前一格，上游修正後落在正確格；早戳記的格兩者本來就對。bac31a3f / 1dac19b7 處理可變幀率與靜止段的 preview / seek，本來源是 CFR，與此匯出無關；93c18b72 是音畫起點對齊，不影響畫面選格。

### 對 concat-egy.1.5 的結論

- **「版本 / 建置差異」假設被排除**：已安裝 App 的同一顆 binary（Oct 19、release、早於 #457）在 headless 下 realistic = **88.41 fps、262% CPU**，與 checkout quick 建置（77–89 fps）同級，在當時 load 18 下仍遠高於回報的 18–22 fps。4 倍落差遠超雜訊帶，單次量測足以區分。
- **「視窗匯出路徑」假設被支持（未直接證實）**：同 binary、同素材類型、同設定，差別只剩從視窗觸發匯出（UI 執行緒 / 預覽 / GPU 合成 / 行程優先權等）。
- **上游 #457 不是速度修正**：它修的是 WebM 匯出的選格正確性，對吞吐無可量測影響。
- **仍未測**：(c) 2.8 h 全長、檔案深處（in-point 遠大於 600 s）解碼、更多 clip / 效果的專案。下一步應在視窗路徑下直接量測（例如在 scratch HOME 開 GUI 實例匯出同一 180 s 段），或至少跑一次 `--in-point 9000` 排除 (c)。
- 提醒：`quick` ≠ release；但 installed（release）與 quick 數字同級，profile 不是 4 倍落差的來源。

## 慢速根因定位：真實專案 30 秒切片（concat-egy.1.5，2026-10-24）

方法：從 on-and-above 的 EP1 時間軸切出 2122–2152 秒，保留原本的 clip 結構（只讀原專案，切片放在 scratch），以 headless 輸出。變體是每次拿掉一類 clip。binary 為上游 971ad1d9 加我們的修正（quick 建置），H.264 1080p30，load 7–10。

| 變體 | 內容 | fps | 每格耗時 |
| --- | --- | --- | --- |
| all | 主影片 + 馬賽克影片 1 + shape 12 + text 11 | 14.6 / 16.3 / 16.9 | ~62 ms |
| no-shape | 拿掉 12 個 shape | 24.9 | 40 ms |
| no-text | 拿掉 11 個 text | 29.3 | 34 ms |
| no-mosaic | 拿掉馬賽克影片（第二次解碼 + pixelate + 矩形遮罩） | 19.1 | 52 ms |
| video-only | 只有主影片 | 80.7 | 12 ms |

假設逐一檢驗：

- **H1 硬體解碼**：排除。30 秒 AV1 片段，強制 VideoToolbox 硬解 84.6 / 91.0 fps，軟解 90.9 / 86.6 fps。
- **H2 視窗路徑**：排除。headless 就重現了 15–17 fps，比視窗回報的 18–22 fps 還慢，視窗沒有額外拖慢。
- **H3 長片後段解碼**：排除。EP3 video-only 在來源約 10150 秒處 86.6 fps，約 6350 秒處 80.6 fps。
- **H4 機器同時忙碌**：次要因素。同一切片在旁邊跑兩個 ffmpeg 解碼時，從 16.9 降到 13.1 fps（約 −22%）。
- **H5 專案內容**：**主因**。疊加的 still（shape 與 text）每個每格約 2–3 ms，23 個就讓每格從 12 ms 變成約 60 ms。馬賽克影片每格約 16 ms。

推論 [UNVERIFIED]：每個 still 的成本和面積無關（一條細線的進度條也差不多貴），像是每個 still 都以全畫面大小合成。下一步要讀 still 的合成路徑（concat-export/src/flatten.rs:52 的「Titles and shapes rasterise separately and rejoin as stills」），並做 profile 確認。

## 修正 B：still 重用同一個 Frame（concat-egy.1.6）

合成器本來就有以 `frame.id()` 為鍵的貼圖快取，但 still 的 decoder 每格轉換都產生新的 Frame（新 id），所以快取永遠沒命中。修正後，輸出迴圈對沒有 cutout 的 still 保存第一次解碼的 `Arc<Frame>`，每格重用。

| 30 s 真實切片（EP1 2122–2152 s） | 修正前 | 修正後 |
| --- | --- | --- |
| all（2 影片、12 shape、11 text） | 17.46 / 16.84 fps | **51.36 / 53.51 fps**（約 3.1×） |
| video-only（對照組） | 80.57 / 84.63 fps | 78.90 / 84.38 fps |

產出物驗收：`golden.py compare` 7/7 PASS，逐格 bit-identical（含 S1 真實切片 900 格與打碼覆蓋）。剩下的差距（52 vs 80 fps）主要來自馬賽克 clip 的第二次解碼，會在 effect-layer-mask（concat-egy.6.2）完成後消失。
