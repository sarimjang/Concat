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
