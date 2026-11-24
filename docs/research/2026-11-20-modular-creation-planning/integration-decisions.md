# 主審萃取與整合來源

此檔保留審查取捨；fresh reviewer 不讀本檔、候選稿或parent-review。

| 整合決策 | 採納來源 | 未直接採納的部分／主審修正 |
|---|---|---|
| D1 canonical graph＋pinned instances | A＋B | 拒絕C以clip list/自動推斷ports作唯一核心；clips importer只作adapter |
| D2 typed ports/units/limits | B＋A | 不把depth當cycle detection；新增composition-surface為待核准詞，不重新定義output-frame |
| D3 shared IR＋最小isolated Picture | A的alpha oracle＋B的source map/lowering反例 | 不採C全數透明flatten；不把必要的compound可再組合能力全部延後 |
| D4 explicit aligned profile | A＋B＋既有時間研究 | 不自行定案一般source-time/grid政策；不做nested media retime近似 |
| D5 lifecycle/font/style | A＋B | detach保持graph，不採C移除instance資料成普通clips；不把style等同外部素材生成 |
| D6 feature document version | 主審直接核對doc.rs＋A/B保護意圖 | 現有future-version refusal已存在；拒絕C維持v2並允許module structure遺失 |
| D7 discovery/schema＋source-aware GUI | B＋A | tool budget採既有規範，不使用C舊測量估計新工具餘裕 |
| D8 actual GUI authority＋caller-bound grant | A/B bridge發現＋主審授權補強 | 保留ProjectLock；不將actorId/taskId視為credential；read/preview/publish scope須受限 |
| D9 same-epoch receipts/cancel/undo | A為保守骨架，B補staged/source-fingerprint | 拒絕C taskId當operationId、optional去重、GC後重送與Project持久TaskSpec保證crash原子性 |
| D10 real executor/resource/measurement | A＋B | 保留C「可查task state與事件分離」概念，但registry放host不放作品；不採C任意40%/5%與排除LLM時間的benchmark |
| No-module/faithful-lowering oracle | C的窄範圍建議＋A/B | 只在可等價子集比較，不以oracle替不可表示的group/shear語意背書 |
| Change-family與M0任務 | 主審重拆 | A/B/C的初始清單都混多個change；本稿僅M0列12個候選任務，其他milestones依owner/archive再細化 |

## 三份方案沒有被平均拼貼

C的主要canonical/compatibility/failure/idempotency/performance契約與使用者需求矛盾，因此不作骨架。它仍保留為完整原始候選，方便核對主審是否公平取捨；不是把它改寫成事後看似合理的版本。

## 執行紀錄

- A/B/C原始Plan在同一次並行工具呼叫啟動。
- 原C服務過載兩次（首次0tools、第二次部分只讀），無proposal，不算完成。
- C改另一個Plan模型重新獨立執行；未提供A/B或主審評語。
- A/B/C三份完成後主審整合；fresh reviewer為全新context，不讀本取捨檔。
- 全程候選planning，沒有修改應用碼、上位BOUNDARIES、active change或現行spec。
