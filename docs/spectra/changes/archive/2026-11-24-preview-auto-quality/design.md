## Context

MonitorPane 用 quality map 保存 per-timeline 的 0/1/2，未選預設 Half。已有 120ms scrub temporal refine 與 main/refine 兩條 lane；pause 與 source pause 不會主動提出新畫面。FrameSpec 本身也是 headless/export 共用型別，不應為 GUI 狀態擴充它。普通播放中的舊一幀仍有顯示價值，不能因播放頭每 tick 前進就把所有結果判過期。

## Goals / Non-Goals

In scope：Auto 預設、Half上限流暢策略、可用預覽區實體像素、300ms靜止後full、GUI request有效性及實際畫面品質提示。
Out of scope：headless preview尺寸、snapshot/export、codec、全域renderer/proxy偏好、改已明選的手動品質、儲存品質設定到專案、無關UI重構。

## Decisions

### 保留手動索引並新增 Auto

0=Full、1=Half、2=Quarter不動，3=Auto；無map entry回3，QualityChanged clamp0..3。Map仍僅視窗記憶體/per-timeline；既有明選值保留。將 sizing/phase 與 request acceptance 提取成純策略型別，供假時鐘與事件序列測試，不依賴Slint或真實GPU。

### 流暢優先與有效實體像素

使用者已選流暢優先。Auto播放及互動/尚未靜止300ms時，s=min(0.5,physical_w/output_w,physical_h/output_h)，依輸出長寬同比例縮放並沿用各邊round/min2/even。physical_w/h為預覽well可用room-w/room-h（不含工具列/邊距）乘Slint Window::scale_factor()；不再次乘native DPI，也不使用zoom後無限增大的stage footprint。使用者放大檢查時，暫停後full提供原始細節。既有介面允許多個 Preview 窗格共用同一影像，因此依 pane identity 分別記錄幾何，採所有可見有效 well 的共同上限（最小 width、最小 height）；回報順序不得改結果。隱藏/零尺寸窗格不壓掉其他有效窗格，已移除 pane 必須從幾何表清除，沒有有效窗格才延後 Auto。

Auto靜止full尺寸沿用手動Full的偶數化規則，moving=false、nearest=false、proxy=false。零/負/非有限幾何視為尚無有效可見區，延後Auto要求且不產生小圖或忙迴圈；收到有效幾何才觸發畫面。手動尺寸不受幾何影響。

### 分離結構失效與播放時鐘

GUI RequestToken包住FrameSpec，帶context epoch、sequence、lane、time、resolved size與phase。Context涵蓋project epoch、timeline、document revision、transient preview revision、source viewer instance、quality、geometry與transport mode；普通播放tick只更新desired time，不改epoch。

結構/模式切換後的舊結果在GPU compose/upload之前丟棄。播放結果同epoch且sequence比已顯示新即可接受，不要求time等於一直前進的playhead，避免慢worker永遠沒有畫面。paused/scrub/refine要求目前requested-time一致，低解析舊refine不得蓋回full。只有與lane outstanding token匹配的完成事件可釋放該lane；project close/open重設lane/timer，因host已丟掉舊projectepoch結果、不會回來釋放busy。

### 合併精確畫格與清晰化排程

保留120ms nearest temporal refine；300ms deadline從真實pause／seek停止／內容或geometry變更起算，不因回傳畫面或重複Request重設。Auto靜止滿300ms記錄full-exact需求；這是發出請求的最早時機，不承諾完成延遲。busy時保留該需求，worker結束後用deferred Pump送出，不能直接重入正在被Studio暫時take走的MonitorPane。

至多一Main及一Refine；保留scrub可繞過既有Refine，其他需求合併最新intent。若120ms與300ms需求同時待處理，full exact滿足兩者，不額外送同時刻低解析。開始播放、來源切換、品質切換或隱藏停止不適用的deadline；暫停與來源播放自然結束都要通知。seek/resize連續發生則300ms去抖，以最後穩定目標為準。

### 顯示實際完成畫面而非請求標籤

Image與displayed-size/policy一起發布，只在成功且可接受的frame更新；等待full時不先標full。Auto顯示Auto與目前實際WxH及必要的正在清晰化狀態，手動picker仍顯示所選tier。沒有影像時顯示待畫面而非假的解析度。preview_clips的live-title echo接受同一resolved dimensions，移除獨立tier sizing的分歧；save_frame_as仍Full，headless完全不改。

### 量測而非保證所有硬體速度

先保存當前Half行為的同環境baseline，再以相同synthetic clips、effects、proxy設定、窗口與DPI比較Auto播放cadence。Half上限只限制像素工作量，並非零成本保證。比較shown fps、repeat/skip與wait分佈；若可重現地退步，任務不得宣告通過，先定位策略/排程成本，不默默改門檻或取消驗收。

## Implementation Contract

1. 純sizing測試：1920x1080/physical1280x720→960x540；physical640x360→640x360；logical640x360/DPR2→960x540；3840x2160/physical1920x1080→1920x1080。ManualQuarter1920x1080→480x270，各手動index結果與原本相同。無選擇Auto、明選Half保持Half、非法index clamp。
2. 假時鐘：暫停299ms不送full，300ms符合條件才排full；busy到400ms則之後pump補送，不能漏；新seek重新起算；重複Request與frame到達不延後deadline。120ms scrub exact原行為保留，full滿足temporal+resolution需求。
3. 慢worker播放測試：request at1.0、playhead已到1.2但sameepoch，frame仍可顯示；結構/quality/source切換、out-of-order sequence、paused舊time與低品質late refine被拒。lane釋放不受不相干token影響，close/open不死鎖。
4. 真實geometry callback與effective scale通知須在Slint編譯及隔離視窗驗證；分割窗格resize、Retina與自訂UIscale只乘一次。源viewer與timeline的pause/seek/naturalend均可進full；snapshot與headless尺寸保持原測試。
5. 所有品質顯示與圖片同時更新，live-title sizing與FrameSpec一致；UI驗收不得只看picker選中Auto就宣告full。保存request/result dimensions與對應像素證據；比較pausefull和手動Full同時刻畫面。
6. cargo/test/build從src，scratch HOME、真實Cargo cache、nice19、offline/locked、j4；workspace只允許loopback。不得用真實專案、sessionMCP或下載素材；使用合成fixture，獨立保存baseline/candidate binary與量測資料，不刪scratch。

## Risks / Trade-offs

- 場景重繪latency受GPU/素材影響 → 300ms只為debounce，記錄實際完成時間與無starvation測試。
- scale事件與Slint尺寸回報順序 → callback合併，讀window有效scale，避免雙重DPI。
- echo/audition沒有document revision → 明確transient revision，不將播放tick混入結構generation。
- Full靜止畫面耗記憶體 → 保留原既有Full尺寸上限，不新增超解析或持有額外無界frame。

## Open Questions

無待決產品取捨。使用者已選流暢優先；實際效能與HiDPI驗收仍須量測，不預先宣告達標。
