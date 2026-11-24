# A-20261121 — 完整視覺模組改速（planning amendment）

User於2026-11-21明確同意建立完整模組改速並繼續規劃。此核可取代M3「遇模組間接retime即拒絕」的待決方案，仍不是實作/provider/同步授權。

## Approved scope

- 整個視覺模組的固定正倍速、平滑正速度曲線與父子模組時間映射。
- 影片、字卡、遮罩、動畫及子模組共同沿映射播放；來源結構保持可編輯，不靠bake。
- M3需使完全落在主軌改速範圍內的模組依既有linkage/retime規則跟隨，不略過、不近似、不增加拒絕例外。
- 明確區分改內容時長與改播放速度；來源covered span、曲線/clock、duration與source sampling必須有測試oracle。

## Not implicitly approved

音訊保音高/模組音訊、倒放、凍結、optical flow、shutter blur、無界或非單調時間程式、非模組既有source-time/grid政策的改寫。這些不得借「完整」自動加入。

## Superseded assumptions

- M2初期只unit-speed、同FPS CFR與無nested media retime，不能再作為本family最終runtime gate。
- M3整批拒絕既有主軌速度變更只因包含module，不採用。
- 已reviewed/M2與其hash保留為歷史retime前快照；先unpark M2，按3Plan→整合→freshcritic重新審查。新通過快照使用revision目錄，不覆寫歷史。

## Impact ledger

| Stage | Disposition |
|---|---|
| M0 | identity/principal/atomicity不改，parked與review有效 |
| M1 | canonical typed graph、immutable drafts/pins、非執行式packages不改；若新TimeMap descriptor需要核心schema變更，必須明列amendment並重審M1，不能改node-v1冒充相容 |
| M2 | 規劃approval撤回待新版；重訂moduleTime/phase/映射組合、固定/曲線速度、解碼選幀與cache/context；沿engine mapping而非手寫source算式 |
| M3 | 等M2新版；把module retime正式接到legacycarry，補先前C2與W1–W5，重新fresh review |
| M4 | 尚未開始；文字動作使用modulePhase，不被錯當timeline clipFraction |
| M5 | 尚未開始；scheduler/authority不改，但驗收含改速相關依賴/資源與版本衝突 |

## Workflow

共用基準改為contract-v2.md；舊v1保留不覆寫。各stage仍三獨立Plan候選、主審整合、freshcritic/修訂複查、CLI analyze/validate、park。新的時間schema/profile須versioned並在handoff表列明舊假設失效，不聲稱舊planned介面已實作。
