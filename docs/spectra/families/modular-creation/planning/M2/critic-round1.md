## Critical

1. **新增 primitives 尚無可實作的完整契約**  
   **位置：** `docs/spectra/changes/composition-visual-runtime/design.md` →「保留結構的IR與registry」；`tasks.md` → 1.2、2.3  
   文件說 descriptor「明列」ports/constraints，但實際只有能力名稱與少量限制。缺少 Curve 的輸入／輸出型別、插值與重複 key 規則；Stagger 如何串接 Curve；Repeat 的 body、index binding、輸出順序與 surface identity；text/image/video 的必要參數；mask 的 coverage 語意。  
   **反例：** Curve 產生動態 px 值，如何合法連到 M1 `shape.rectangle` 的 px binding？不同實作者可各自引入 signal 型別、隱式求值或修改舊 schema，沒有共同驗收答案。  
   **最小修正：** 補版本化 descriptor 表，固定每個新增 node 的完整 signature、constraints、求值與錯誤規則；明示如何使用既有 M1 bindings 而不改 node-v1。

2. **root surface 到 output extent 的映射未定義**  
   **位置：** `design.md` →「Isolated Picture、幾何與色彩」「同一取樣context與strict資源」  
   child placement 禁止 implicit fit，但 SampleContext 可另指定 output extent，沒有 root-to-output 映射。  
   **反例：** root 是 100×100，output 是 200×100：應右側透明、水平拉伸、等比縮放，還是拒絕？目前都沒有明確規則。這也影響 mask、效果 px 與降低解析度 preview。  
   **最小修正：** 固定 root logical pixels→output pixels 的顯式映射及裁切順序；最小首期方案是 exact 要求 extent 相等，非相等僅接受另行定義的 preview profile。

3. **artifact 發布與 terminal outcome 尚未形成同一提交邊界**  
   **位置：** `design.md` →「真正的standalone artifact介面」；`specs/module-authoring/spec.md` → “Authorized standalone visual artifacts”  
   「全部 frames 成功才公開 manifest」只解決部分序列，不充分保證 manifest、ACL、artifact identity 與 ledger outcome 原子可見。M1 的 publication commit-record 是另一種操作，不能只引用 retries 就自動涵蓋新 artifact store。  
   **反例：** manifest 已公開，receipt 安裝失敗或 revoke 插入兩者之間；matching retry 沒有可恢復的原結果，或已取消工作仍留下可讀 artifact。  
   **最小修正：** 指定 artifact commit-record／等效原子提交點，同時安裝 manifest references、ACL 與預留 outcome；與 cancel/revoke 排序，定義提交後 cancel，以及丟 reply／寫入失敗的恢復測試。

## Warning

4. **media sourceTime 不等於已定義的解碼影格選擇**  
   **位置：** `design.md` →「同一取樣context與strict資源」  
   `Clip::source_time_at` 只提供時間映射（`src/crates/concat-core/src/timeline.rs` → `source_time_at`）；沒有解決 VFR、不同來源 FPS、PTS gaps 或時間落在兩個 frame 間的選擇。禁止 exact nearest，卻未指定合法選法。  
   **反例：** 24fps 影片置於 30fps root，boundaries/source-in 均對齊，但多數 sample 不等於來源 PTS。  
   **最小修正：** 固定 exact decoder 選幀規則及缺 frame 政策，或明確限制可接受來源；另固定 Clip 的 speed/hold/retime 設定，避免繼承未授權的時間模式。

5. **Color 與 raster leaf 的入口解釋不完整**  
   **位置：** `design.md` →「Isolated Picture、幾何與色彩」  
   linear-premultiplied working 與 sRGB output 已明確，但 M1 `literal.color` 僅為 RGBA 數值，未指定它在 M2 是 sRGB 編碼值還是 linear；text/image 的 alpha association、未標記色彩資料也未固定。  
   **反例：** Color(0.5,0.5,0.5,1) 可輸出約 128 或 188；兩者仍符合目前「進入時轉換一次」描述。  
   **最小修正：** 增加各 leaf 的輸入 transfer/primaries/alpha-association 表，以及 unknown metadata 的拒絕規則和灰階／透明邊緣 oracle。

6. **有界資源尚缺 staging 清理失敗的計帳契約**  
   **位置：** `design.md` →「Prepared jobs、cache與資源admission」「真正的standalone artifact介面」  
   有 staging bounds 與 artifact TTL，但未說明失敗、cancel、TTL 後刪除失敗的檔案仍占 quota。M1 publication 明確要求此點；M2 新 artifact staging 未明確承接。  
   **反例：** 反覆取消並使 cleanup 失敗，邏輯 artifact count 歸零，磁碟仍持續增長。  
   **最小修正：** staging、committed、expired-but-not-deleted bytes/count 全部計帳，實際刪除成功才釋放；cleanup backlog 有限，滿額拒新，加入失敗注入驗收。

## 規劃核可與缺陷分開

- M1 archive／drift／apply 授權是後續實作門，不是本次規劃缺陷。
- standalone PNG＋manifest、不建立 M3 Project instances，範圍本身一致。
- M1 qualified identities、immutable fonts/resources、cache 授權與 GPU draining 的方向未見直接矛盾；這不代表已完成 runtime 驗證。
- 上述六項應於 **park 前全部解決並重審**。

僅讀取指定 artifacts、family/M0/M1 契約與相關來源；未讀候選／parent review／背書，未執行 CLI、測試、網路或修改。
