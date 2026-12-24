# 從分鏡到可驗收的能力：十五個研究方向

2026-12-17｜研究快照，不是功能發布。基準是本機 `93584702` 加已整合未提交模組。沿用[首輪的來源與使用邊界](README.md)、[15 個本機專案的版本、位置與授權表](../../spectra/families/social-editing/editing-expertise.md)及[20 組剪輯案例](../../spectra/families/social-editing/capability-internalization.md)。這次重查 15 個本機 HEAD 短碼與指向檔案，未重跑第三方軟體。研究只傳送公開技術問題；不附私人素材、影格、路徑或對話。

## 來源怎麼用

技術查詢以 Context7 的 MCP、OpenTimelineIO 文件，Firecrawl Developer Index 的 HarfBuzz、OpenColorIO 等原始段落，及標準組織與作者頁交叉確認。下表第一欄為查證線索，後兩欄是設計推論與待驗成本，不能反推作者工具。除明列可取用資料外，預設只借鏡概念、自寫測例與 Rust 邏輯，不複製程式、規範文字、標註、模型、示例資產或字型。引入任何特定版本前另查授權、聲明義務、專利、相依項和素材權；目前無匯入。

| 研究 | 第一手來源與可借鏡的事實 | 轉成 Concat 責任 | 主要成本與不能承諾的事 |
|---|---|---|---|
| K01 攝影 | [CameraBench](https://arxiv.org/abs/2504.15376) 區分運動與參照系；[OpenUSD](https://openusd.org/release/api/class_usd_geom_camera.html) 分列焦距、成像面與對焦 | CL1 區分數位推近、變焦、推軌；D1 只規劃可證的視野 | 需跨幀背景線索；平面放大不能證實焦距改變或透視 |
| K02 導演 | [Virtual Cinematographer](https://www.microsoft.com/en-us/research/publication/the-virtual-cinematographer-a-paradigm-for-automatic-real-time-camera-control-and-directing/) 把情境手法與幾何機位分開 | S4a 依事件選順序及停留；E0 管限制，不另建故事狀態機 | 限候選數；實錄不可為構圖移動演員或捏造操作 |
| K03 構圖 | [Cinemachine](https://docs.unity3d.com/Packages/com.unity.cinemachine@3.1/manual/CinemachinePositionComposer.html) 的畫面定位、阻尼與容許區 | D1 比固定與跟隨，VC1 比前後重心，E9 分開評理解 | 跟拍需逐窗定位；目標中心不是眼動資料，不追同名背景 |
| K04 動畫 | [Lasseter 1987](https://doi.org/10.1145/37402.37407) 討論將傳統動畫原則用於電腦動畫 | MC1 控預備、弧線、主次延續；演出清楚與吸引力交 E9，不做十二個開關 | 多物件需要檢查重疊及收束；錯時不能吃掉閱讀時間 |
| K05 群組 | [GSAP Staggers](https://gsap.com/resources/getting-started/Staggers/) 分開排序、總分布與逐項間距 | MC1 自行產生排列、軌道、聚散與穩定次序，接 M2 的 Repeat／Curve／Stagger | 限物件、曲線與展開成本；彈性曲線非剛體模擬，不內嵌 JS |
| K06 剪接 | [OpenTimelineIO](https://github.com/AcademySoftwareFoundation/OpenTimelineIO/blob/main/docs/tutorials/otio-timeline-structure.md) 轉場可引用兩側媒體，描述可存在但媒體餘量不足 | VC1 先比較硬切，S4a 核實可用區間再考慮重疊；不用 OTIO 取代引擎時間 | 先過濾受保護切點再配對；不得暗補畫格。形似不等於連續變形 |
| K07 光影 | [MaterialX](https://github.com/AcademySoftwareFoundation/MaterialX) 分離材質描述與實際著色，主庫標 Apache-2.0 | V1 用有界二維光層表達環境、輪廓、掃光與投影順序 | 每層有合成成本；不把反光貼圖說成折射，不移植其 C++ 或示例 |
| K08 色彩 | [OpenColorIO](https://opencolorio.readthedocs.io/en/latest/guides/authoring/displays_views.html) 區分場景、檢視轉換及顯示空間 | DS1 交換配色角色，Q1 另驗解碼矩陣、亮度和對照區 | 同畫面不同顯示設定不能共用最終像素；換色不做 HDR 承諾 |
| K09 文字 | [HarfBuzz](https://harfbuzz.github.io/getting-started.html) 依字型、書寫方向及語言塑形，部分接點切分須重新塑形 | A7/A8 沿用 M4 安全單位和完整可讀區間，DS1 不拆字 | 重排會影響版面快取；缺字型不能私下載或替換 |
| K10 聲音 | [ITU-R BS.1770-5](https://www.itu.int/rec/R-REC-BS.1770/en) 定義節目響度與真峰值量測 | E6 混音、AU1 產音軌、B1/B2 拍點、Q1 核驗同版量測；聽感獨立 | 按聲道與樣本長度計；無聲不能推拍、節奏或創作者偏好，標準不是平台目標值 |
| K11 渲染 | [OpenUSD](https://openusd.org/release/user_guides/render_user_guide.html) 的攝影機規格與 [MaterialX](https://github.com/AcademySoftwareFoundation/MaterialX) 的材質交換是不同責任 | M2/M3 先做二維；已分層的深度錯位可標視差近似；核准預渲染片只作葉媒體 | 分層占記憶體；視角缺失不可補造。完整三維、任意 shader、外部執行另決策 |
| K12 術語 | [PSL](https://arxiv.org/abs/1508.07593) 一鏡一句；[SKOS](https://www.w3.org/TR/skos-reference/) 區別詞名和概念關係 | CL1 自寫最小中英對照；[Wikidata 結構化資料](https://www.wikidata.org/wiki/Wikidata:Licensing) CC0 可作別名候選，固定來源版本與審核人 | 按需查詞；FS 在 [CineScale](https://cinescale.github.io/shotscale/) 與 [MovieShots](https://movienet.github.io/projects/eccv20shot.html) 歧義。前者非學術另需核准，不打包兩者資料 |
| K13 反向分鏡 | [CameraBench](https://github.com/sy77777en/camerabench) 是理解與標註先例，非原作工程或生成器 | E8 共用 CL1 概念標出觀測、假說、信心、缺口；只讓 S3 取用授權摘要 | 分段抽樣後複核切點；單一畫面不能識別真實機位，資料申請及資產權利另核 |
| K14 代理成本 | [MCP 工具介面](https://modelcontextprotocol.io/specification/2025-06-18/server/tools) 區分列舉與呼叫；[現有規格](../../spectra/specs/mcp-tool-surface/spec.md) 已有索引與單命令描述 | AC1 提供短摘要、指定概念詳情、局部差異；不規定八個新工具 | JSON 位元組不是 token；計入描述、媒體、失敗回合和二次推論，不隱藏費用 |
| K15 批次 | [既有 GPU](../../../src/crates/concat-render/src/gpu.rs) 以畫格身分重用紋理；[M2-wide](../../spectra/families/modular-creation/reviewed/M2-wide/runtime-profile-v2.md) 規劃完整求值脈絡 | BC1 管候選、選樣和資源預算，M2 管快取與取消，RV1 算語意差異 | 組合乘積先查溢位，分別量冷暖耗時、尖峰與失效範圍；命中不授權取用 |

## 哪一部分值得先做

- 教學片的失敗也適用於動態設計。R16 失追時不能繼續引導；R17 差一幀、R17B 缺樣本、R18 色彩矩陣、R19 改速交界多命中都應以合成反例保留。R19 的 40 個影片片段共用預合成來源，即使片段可編輯也不能獨立關燈。先要求能改一個角色再談量產。
- 參考 A：跨區塊尺度相對 0.40 秒在 6.97 秒約增 11%，不是已知焦距、三維推軌或全程穩定追蹤；以背景尺度變化和物件相對運動分開做合成對照。參考 B：相似圖形可以硬切；同一組 56 個保留點的縮圖估測中，9 個位置的線性插值平均偏差 3.326 px，改取另外 13 個位置為 3.734 px。非人工真值，亦非通用門檻；設計應能宣告弧形與誤差而不是讓代理堆點。兩片音軌都無非零樣本，不推原作聲音。這些觀察不提供再製權。
- 最值得先否證：若同樣一句「固定鏡頭，物件繞行」必須靠長手冊或手填位置才能讓新代理理解，增加詞量無法解決問題。若理解正確但同一效果無法重開再改，先修能力綁定，不做更多模板。

## 替代路線與決策條件

| 路徑 | 最有利情況 | 失敗時如何處理 |
|---|---|---|
| 低階命令 | 單次微調且呼叫端知道精確值 | 需重排群組或跨比例時保留為成本基線，不變成唯一入口 |
| 固定模板 | 素材和版面完全相容，替換成本低 | 不能單改角色就明示限制；同樣品質且更省時則優先用既有模板 |
| 專業詞＋受限結構 | 跨素材重用、多次局部改動；本輪優先驗證 | 若常誤解主體或額外查詢抵消節省，縮小詞集、改善回覆再比較 |
| 任意腳本 | 研究少見效果的自由度高 | 不進產品執行面；有重用證據才評估原生化，不把腳本藏到伺服器 |
| 外部渲染／完整三維 | 真實視角、折射或彎曲是硬需求 | 目前只允許提出需補素材的限制；另審費用、權利、執行邊界與可編輯性 |

同一場景可能選不同路徑。沒有足以估算成功機率、節省比例或每片成本的配對樣本；先用[正式規劃的比較方式](../../spectra/families/social-editing/creative-language.md#代理成本)量測，不以推測的百分比排序。
