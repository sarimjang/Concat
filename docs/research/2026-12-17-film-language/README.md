# 讓第一次接觸 Concat 的 Agent 用分鏡語言工作

2026-12-17｜公開來源研究與介面假設，非正式規格、工具清單、支援聲明或資料授權。未匯入第三方語料、影片、模型或程式。未修改剪輯專案。

## 要驗證的事

若 Agent 熟悉影像製作術語，只看精簡工具描述與素材角色，能否像交付分鏡表一樣提出候選，不必先讀 Concat 手冊、寫腳本或提供逐幀幾何？這是假設，不是已驗證的模型能力。使用者仍只需用自己的話說意圖。

**例：**「原料圍著瓶子轉，鏡頭不要轉，最後讓我看清楚標籤。」這裡有三個不同要求：物件群相對於產品移動、相機鎖定、標籤最終可讀。若只搜到 `orbit` 就環繞運鏡，三者可能全部做錯。固定攝影機也不禁止切到另一個固定特寫，除非另有限制不得切鏡。

## 公開來源的用途與邊界

查詢途徑：Context7（OpenUSD）、Firecrawl Developer Index MCP（PSL、CameraBench、CineScale、MovieShots、GSAP）及原始發布頁。表內是設計借鏡，不規定相依套件。

| 來源 | 可用線索 | 使用界線 |
|---|---|---|
| [Wikidata Q1528025](https://www.wikidata.org/wiki/Q1528025) 與 [Q260899](https://www.wikidata.org/wiki/Q260899) | `tracking shot` / `travelling shot`、上位概念 `shot`；可用 [EntityData JSON](https://www.wikidata.org/wiki/Special:EntityData/Q1528025.json) 取得多語標籤及別名 | [結構化資料 CC0](https://www.wikidata.org/wiki/Wikidata:Licensing)。不延伸至連結圖片、百科文章。別名只當檢索候選，須核對專業語義和繁中慣用語。|
| [W3C SKOS](https://www.w3.org/TR/skos-reference/#labels) | 區分首選詞、別名、縮寫、相關但非等價的概念，以及不同詞表的對映 | 參照結構即可；詞彙關係不等於可執行規則。無須引入 RDF 執行環境。|
| [Prose Storyboard Language](https://arxiv.org/abs/1508.07593) | 以電影製作常用詞、一鏡一句描述分鏡；人和機器都能讀 | 參考方法，不複製文法、範例或解析器；不要求 Agent 先學一套新語法。|
| [CameraBench](https://github.com/sy77777en/camerabench) · [論文](https://arxiv.org/abs/2504.15376) | 相機、地面、主體參照系；區分旋轉、平移、變焦、跟拍與穩定度；允許多個運動共存 | 是理解與評估資料，不是運鏡實作。訓練資料另有申請程序，不將影片、字幕或標註打包進產品。|
| [CineScale](https://cinescale.github.io/shotscale/) · [MovieShots](https://movienet.github.io/projects/eccv20shot.html) | 景別詞彙；兩者的 `FS` 分別是 Foreground Shot 和 Full Shot | 前者資料限研究，非學術使用須先另獲核准；不匯入兩者資料。無詞表來源的歧義縮寫不可直接執行。|
| [He、Cohen、Salesin：The Virtual Cinematographer](https://www.microsoft.com/en-us/research/publication/the-virtual-cinematographer-a-paradigm-for-automatic-real-time-camera-control-and-directing/) | 依場景事件選擇景別與切換時機，底層共用鏡頭定位模組 | 原研究是虛擬 3D 場景。既有實錄不可移動演員或補造不可見角度。|
| [Unity Cinemachine Position Composer](https://docs.unity3d.com/Packages/com.unity.cinemachine@3.1/manual/CinemachinePositionComposer.html) | 主體的畫面位置、容許移動區、阻尼、硬邊界；過度預測可能放大抖動 | 行為設計參考，不移植程式；穩定跟隨與主體辨識分開驗。|
| [GSAP Staggers](https://gsap.com/resources/getting-started/Staggers/) | 群組錯時可只指定起點、方向、總展開時間或逐項延遲 | 動畫控制參考；最後一項開始時間不等於所有動畫結束時間。|
| [OpenUSD Camera](https://openusd.org/release/api/class_usd_geom_camera.html) · [渲染指南](https://openusd.org/release/user_guides/render_user_guide.html) | 焦距、成像面、光圈、對焦距離及單位契約 | 參數定義不是渲染能力。不可把任意縮放直接宣稱為某一焦距。|

## 建議介面：像分鏡表，不像時間軸指令

以下只是兩份不同意圖的研究樣例，不是現行 MCP。場景角色由素材清單提供，不接受以模糊名稱猜物件。Agent 解讀自由語句；Rust 只解析受限的欄位與已審核術語，不需再呼叫第二個模型。

```json
[
  {"subject":"product", "camera":"locked-off", "action":{"subject":"ingredients", "move":"orbit", "around":"product"}, "end":"label legible"},
  {"subject":"product", "camera":"orbit", "around":"product", "action":{"subject":"ingredients", "move":"still"}, "end":"label legible"}
]
```

第一個例子若只有一張已合成的照片，缺可獨立移動的原料；第二個例子若只有正面平面素材，缺其他視角或可用的立體場景。兩者都不能只旋轉整張照片。若有合適素材，還要確認該建置有對應的可用能力。標籤可讀是驗收意圖，需具體播放尺寸、核准文字與檢視證據；不能單憑畫面放大判定已通過。

詞條應記錄概念與版本、領域、慣用名和別名、來源與使用條件、容易混淆的概念、必要角色、適用素材、可觀察結果和反例。動態查詢本機能力，詞庫不保存可能過期的「支援」旗標。判定分為：能精確規劃、只能近似（需明示差異並另獲允許）、缺資料或有歧義、無能力、受保護限制阻擋。計畫可行不代表已授權套用或已驗成品。

## 與現有設計的接點

沿用 [E4 鏡頭語言](../../spectra/families/social-editing/editing-expertise.md) 與 [能力內化](../../spectra/families/social-editing/capability-internalization.md)：術語是入口，S3 選策略、D1 規劃構圖與鏡頭、S4a 安排事件與分鏡、RC1 核對配方、M1–M3 負責可組合與可編輯實例、S4b 在授權後才套用。E8 日後可共用概念描述觀測，但不能從成片放大直接判定拍攝時曾推軌。這些是角色分工，並非全部已實作。

API 和 MCP 共用同一份解讀結果，常用詞直接試規劃，僅遇衝突才查局部詞義。批次引用一次分鏡與一組素材角色，回傳方案識別、共通判定與例外，不逐片回傳所有關鍵幀。不把全詞典塞進 `tools/list`，維持既有 150,000 bytes 以下門檻。

## 如何證偽

同一模型、素材、限制和畫質門檻，分別用現有低階工具、固定配方、專業術語入口。在乾淨對話只給工具描述與素材角色，不給 Concat 手冊或範例答案。分開量首次及後續操作的成功率、含工具描述與回傳的總 token、往返次數、首張可用預覽耗時、改錯對象率、局部修改後未指定層是否保持、盲評偏好。測不同模型與中英文，不把已熟悉專案的 Agent 當冷啟動結果。

反例：`FS` 未指明詞表；只有平面素材卻要求真推軌；指定鎖鏡卻讓相機繞行；日曆中心錯時改成邊緣錯時後沿用舊時序；推近會裁掉授權選項。若靠長手冊、反覆查詞或寫一次性腳本才能通過，或以近似效果冒充精確執行，即使輸出好看，低負擔假設仍不成立。
