## Context

`concat-egy.6.6` 要求支援在目標視窗移動時，讓矩形遮罩透過關鍵影格跟隨目標移動，取代切割大量短片段或以聯集大框過度遮蔽的做法。

專案目前已具備所有必要前置並已 archive：
- `concat-vision::stabilize::track` 已提供純 CPU 的灰階影像金字塔（`Pyramid::of`）、金字塔 Lucas-Kanade 光流（`Pyramid::flow`）與 Shi-Tomasi 角點偵測（`Pyramid::corners`）。
- `concat-host::frames::each` 已提供依 `sourceTime` 順序解碼並回報影格時間戳的無寫檔串流介面。
- `concat-project::mask_rect` 與 `setClipMaskRect`（`mask-pixel-rect`、`effect-layer-mask`）已完整定義 `output-frame`、`media-source`、`clip-picture` 之間的像素矩形轉換，並支援 `Video` 與 `Layer` 的 `shape-mask`／`layer-mask`。
- `concat-project::model::KeyTolerance`（`keyframe-time-precision`）已將 `keyEpsilon` 改為依 active timeline 幀率計算的半幀容差，解決長片段無法密集寫入 `clipFraction` 關鍵影格的問題。
- `concat-api::ocr` 與 `concat-mcp::tools` 已建立單一背景工作（`start` / `status` / `cancel`）與單一 MCP 工具整合模式。

另一方面，`concat-egy.3.15`（微秒映射與輸出幀格量化差異）目前維持待決，不可在本 change 擅自更改全域時間對齊政策。因此本設計將 v1 明確限定在平移追蹤（translation-only）與常速 1×、對齊輸出幀格的片段，使 `mask-tracking` 能安全獨立交付。

## Goals / Non-Goals

**Goals:**

- 提供純 CPU、可重現的 ROI 平移光流追蹤器，對目標矩形在指定 `sourceTime` 範圍內逐幀追蹤並輸出位移軌跡。
- 在遮擋、低紋理、點數不足或前後向光流不一致時明確回報追蹤遺失（`lost` 與遺失時刻），拒絕靜默漂移。
- 以 Douglas-Peucker 演算法簡化位移軌跡，在可控的關鍵影格數量下，對每一個可見影格維持目標空間覆蓋率 ≥ 98%，且不得以過度放大遮罩框（oversizing）矇混過關。
- 提供唯讀背景追蹤工作 RPC（`maskTrack.start`、`maskTrack.status`、`maskTrack.cancel`）與單一可復原編輯指令 `applyMaskTrack`，先完整驗證再原子寫入 `Clip.mask` 與 `maskX`／`maskY` 關鍵影格。
- 提供 MCP `mask_track` 工具並於 `version` 宣告 `mask-tracking` 能力，維持 MCP `tools/list` 總大小低於 150,000 bytes。

**Non-Goals:**

- OCR 或自動偵測初始框（seed 矩形一律由呼叫者提供）。
- 更改全域時間對齊政策（`concat-egy.3.15` 維持待決；不改 `source_map` 或 export 幀格量化）。
- 縮放、旋轉、仿射或透視形變追蹤（v1 僅支援剛性平移，遮罩寬高維持初始值）。
- 非 1× 變速、曲線變速、freeze 或未對齊輸出幀格之片段的追蹤套用（v1 明確拒絕）。
- 追蹤中途遺失時仍部分套用關鍵影格（v1 要求全程未遺失才允許套用）。
- 引入任何新的 ML/ONNX 模型、外部網路請求或桌面 GUI 追蹤面板。

## Decisions

### ROI 平移光流追蹤與明確遺失判定

**選擇**：在 `concat-vision::track_region` 新增 ROI 追蹤器，直接使用既有 `Pyramid::of`、`Pyramid::flow` 與 ROI 範圍內的 `Pyramid::corners`（不呼叫全域相機運動用的 `Tracker::push`）。每一步對 ROI 內角點執行前向與後向光流（forward-backward round-trip 一致性檢查），以中位數／RANSAC 估計二維平移量 `(dx, dy)`，並在有效內點（inlier）數低於門檻、內點比例過低、殘差超標或目標移出畫面時立刻回報 `Lost { at_source_time, reason }`。

**理由**：`Tracker::push` 估計的是整張畫面的全域相機運動，用於靜止桌面上的移動視窗會把背景當成主體而失效；直接重用底層 `Pyramid::flow` 與 `corners` 限定在 ROI 內取點，零新增外部依賴且全平台一致。明確遺失判定能避免遮擋後遮罩停在錯誤位置造成隱私外洩。

**替代方案**：引入 ONNX 通用物件追蹤模型（OSTrack/NanoTrack）— 需下載與驗證新權重、增加授權與跨平台風險，對螢幕錄影視窗平移非必要。

### Douglas-Peucker 軌跡簡化與誤差上限

**選擇**：先在 `media-source` 像素座標系以 Ramer-Douglas-Peucker（RDP）簡化逐幀軌跡（以像素偏差上限 `tolerancePx` 控制，預設值依目標框短邊與 2% 覆蓋餘量推導並設安全上界，必保留起點與終點），再轉換為目標片段的 `clip-picture` `maskX`／`maskY` 關鍵影格；且不對原始寬高做任何額外放大以換取覆蓋率。

**理由**：在像素座標系簡化可直接保證線性插值後每幀中心誤差有界，避免不同長寬比下 `mask-units` 誤差不對稱。保留起點與終點可確保片段邊界值準確；禁止過度放大框可確保驗收條件「每幀覆蓋目標 ≥ 98%」是靠追蹤精度達成，而非畫出全畫面遮罩。

**替代方案**：固定每隔 N 幀取樣 — 靜止段產生大量冗餘關鍵影格，急轉彎處又可能漏失轉折點。

### 背景工作生命週期與唯讀追蹤階段

**選擇**：比照 `concat-api::ocr` 實作單一背景工作槽位（`maskTrack.start`、`maskTrack.status`、`maskTrack.cancel`），底層透過 `concat-host::frames::each` 依序解碼 `[start, end)` 的取樣幀（預設依素材幀率逐幀，或依呼叫者指定步長），執行追蹤期間不寫出暫存影格檔、不修改專案文件與復原歷史。

**理由**：追蹤屬耗時計算，必須可輪詢進度與取消，且與文件寫入分離，讓呼叫者（包含 MCP agent）能在套用前檢視追蹤是否全程成功、關鍵影格數量與任何遺失回報。

**替代方案**：同步 RPC 直接追蹤並寫入專案 — 長片段容易逾時，且難以在失敗或遺失前先檢視結果。

### 單步原子寫入與 v1 片段准入邊界

**選擇**：在 `concat-project` 新增 `Command::ApplyMaskTrack`，採用先完整預檢與暫存（stage）、全數通過後才寫入的原子模式：
1. 檢查目標 clip 必須存在於 active timeline，且為 `Video` 或 `Layer`。
2. v1 准入檢查：片段必須為常速 1×（無變速曲線、非 freeze），且其 `start`、`duration`（以及 `Video` 的 `source_start`）皆須落在 active timeline 輸出幀格上（容許微秒級取整誤差，不擅自更改 `concat-egy.3.15` 政策）。
3. 片段不得含有 `scale`、`offsetX`、`offsetY`、`rotation` 關鍵影格，且不得開啟穩定化。
4. 追蹤結果必須完整覆蓋目標片段區間且無任何遺失（`lost` 狀態一律拒絕套用）。
5. 驗證全部通過後，將初始矩形設為 `Clip.mask`（`shape: rectangle`），清除目標屬性既有遮罩軌跡後以 `set_key_with_tolerance`（沿用 active timeline 的 `KeyTolerance`）寫入簡化後的 `maskX`／`maskY` 關鍵影格，整筆操作記為單一 undo step。

**理由**：在 `concat-egy.3.15` 尚未定案前，將 v1 限制在 1× 與輸出幀格對齊的片段可保證 `source_map` 與 export 渲染畫面逐幀一致；拒絕部分遺失套用可防止靜默漏遮。

**替代方案**：允許對非 1× 或未對齊幀格片段近似套用 — 會引入最高可達數幀的偏移（見 `docs/research/2026-11-18-time-grid/REPORT.md`），違反每幀 ≥ 98% 覆蓋率承諾。

### 座標空間換算與禁止暴露內部座標

**選擇**：外部請求（`maskTrack.start` 與 `applyMaskTrack`）的 seed 矩形與軌跡點一律明確標註 `space ∈ {media-source, output-frame}` 與 `unit ∈ {px, fraction}`；`stabilize-space` 嚴格限制於 `concat-vision` 內部，不得出現在任何 RPC、指令或 MCP schema。寫入 `Clip.mask` 與 `maskX`／`maskY` 時一律透過 `concat-project::mask_rect` 換算為 `clip-picture` 的 `mask-units`。

**理由**：完全遵守 BOUNDARIES §a1.1 與 §d，避免重演既有報告中的錯誤換算公式。

## Implementation Contract

### 範圍邊界

- **In Scope**：
  - `concat-vision::track_region`：ROI 角點選取、前後向金字塔 LK 光流平移估計、遮擋／低紋理遺失偵測、RDP 軌跡簡化與合成視窗拖動回歸測試。
  - `concat-api`：`maskTrack.start`、`maskTrack.status`、`maskTrack.cancel` 背景工作管理、`version` 能力字串 `"mask-tracking"`、JSON schema 與契約測試。
  - `concat-project`：`Command::ApplyMaskTrack`（`applyMaskTrack`）、v1 片段准入與原子預檢、透過 `mask_rect` 與 `KeyTolerance` 寫入 `Clip.mask` 與 `maskX`/`maskY`、單步 undo/redo 測試。
  - `concat-mcp`：`mask_track` 工具（整合 start / wait / cancel）、舊版視窗能力檢查、維持 `tools/list` 低於 150,000 bytes 測試。
- **Out of Scope**：
  - 修改 `concat-project::source_map`、`concat-export::resolve` 的時間對齊行為（`concat-egy.3.15`）。
  - 修改既有 `stabilize::Tracker` 全域相機穩定演算法或快取格式。
  - 新增旋轉／縮放／仿射遮罩追蹤、`maskWidth`/`maskHeight`/`maskRotation` 自動動畫或 OCR 自動起框。
  - 新增桌面 Slint GUI 面板。

### 可觀察介面與資料形狀

- **RPC `maskTrack.start`**：接受 `{ path, mediaId, seedRect: { x0, y0, x1, y1 }, space, unit, start?, end?, every?, tolerancePx? }`（`space` 預設 `media-source`，`unit` 預設 `px`，`start`/`end`/`every` 為 `sourceTime` 秒）。立即啟動單一背景工作並回傳 `{ job, mediaId, start, end, every, samples }`；已有追蹤工作執行中時回傳錯誤碼 `busy`。
- **RPC `maskTrack.status`**：接受 `{ job? }`，回傳 `{ job, state, done, samples, lostAt?, lostReason?, keyframes, rawSamples, simplifiedCount }`；`state ∈ { running, finished, failed, cancelled }`；追蹤途中遺失時狀態為 `finished` 並附帶明確 `lostAt` 與 `lostReason`（不靜默回傳漂移軌跡）。
- **RPC `maskTrack.cancel`**：接受 `{ job? }`，中止進行中工作並回報 `cancelled`。
- **Edit Command `applyMaskTrack`**：接受 `{ clipId, points: [{ sourceTime, rect }], space, unit, shape?, invert? }`（或由對應時間點與 `media-source`/`output-frame` 矩形構成的簡化軌跡），驗證全部准入條件後於單一步驟寫入 `Clip.mask` 與 `maskX`/`maskY` 關鍵影格；任一違規回傳具名拒絕訊息且不改動專案。
- **MCP `mask_track`**：單一工具依參數分派啟動、輪詢等待（`timeoutSeconds` 預設 60、上限 600）或取消（`cancel: true`）；目標視窗 `version` 不含 `"mask-tracking"` 時先回報需更新 Concat。

### 錯誤與失敗模式

- 參數無效（無效 `mediaId`、空框 `x0 >= x1` 或 `y0 >= y1`、非有限數值、`start >= end`、`end` 超過素材長度、不支援的 `space`/`unit`）→ 啟動前直接拒絕並指出欄位名稱，不建立工作。
- 工作執行中重複呼叫 `maskTrack.start` → 回傳 `busy`，原工作不受影響。
- 追蹤過程發生遮擋、純色無紋理或有效光流內點不足 → 明確標記 `lostAt` 與 `lostReason` 並停止推進。
- `applyMaskTrack` 遇到非 `Video`/`Layer`、非 1× 變速／曲線／freeze、未對齊輸出幀格、具 placement keyframe、已穩定化、未涵蓋目標區間或軌跡標記遺失 → 原子拒絕並說明原因，專案與復原歷史維持不變。

### 驗收條件

- 合成視窗拖動測試片（含純平移與折返移動）：追蹤並套用 `applyMaskTrack` 後，**每一個可見影格**上遮罩對目標區域的空間覆蓋率 ≥ 98%，且遮罩面積不得超過目標面積加上明確容許邊界（防止全畫面遮罩作弊），簡化後關鍵影格數顯著小於原始總幀數。
- 遮擋／低紋理測試片：追蹤明確回報 `lostAt`，且呼叫 `applyMaskTrack` 時原子拒絕。
- `applyMaskTrack` 單次 undo 後專案文件逐欄還原，redo 後重現相同遮罩與關鍵影格。
- MCP `tools/list` 總位元組數低於 150,000 bytes。

## Risks / Trade-offs

- [低紋理或視窗內容突變導致角點失效] → 採用前後向光流一致性與最低內點門檻，一旦不足立即回報 `lostAt` 而非靜默漂移，讓呼叫者改採分段 seed 或人工調整。
- [v1 拒絕非 1× 與未對齊幀格片段限制部分專案] → 拒絕訊息明確指出原因與暫時解法（先切齊幀格或使用常速片段），待 `concat-egy.3.15` 拍板後再於後續 change 放寬。
- [高幀率長片段解碼時間較長] → 以背景工作提供進度與取消，並允許呼叫者指定 `every` 取樣步長。

## Migration Plan

- 不變更 `.concat` 專案檔格式；`applyMaskTrack` 僅寫入既有 `Clip.mask` 與 `Clip.keys`（`maskX`、`maskY`）。
- 舊版視窗尚未包含 `mask-tracking` 能力時，MCP `mask_track` 會在送出 RPC 前偵測 `version` 並回報需更新 Concat。

## Open Questions

- 無阻擋 v1 的未決問題。縮放／旋轉追蹤及非 1×／非幀格對齊片段的支援，明確留待 `concat-egy.3.15` 決策完成後另案規劃。
