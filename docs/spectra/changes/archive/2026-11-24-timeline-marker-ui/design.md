## Context

後端已有 Timeline.markers 與 AddMarker/UpdateMarker/RemoveMarkers，舊 ruler 菱形是 clip keyframes 不是 markers。Studio::begin_echo 可暫態預覽，apply 以 session 寫入並 after_change 增加 revision；undo/redo 清除 echo。keymap::resolve 實際依 ACTIONS 順序比對，不能只相信註解的 overrides-first。M 已是 mute，Shift+M 在本機所有既有 defaults/UI bindings 查核未占用。

## Goals / Non-Goals

In scope：marker 發布、旗標/重疊選擇、chapter 新增、選取跳轉、拖動、改名、刪除、focus/lifecycle 防護及 GUI/API 文件一致性。
Out of scope：後端命令語意、marker kind 的新編輯器、批次多選、畫面章節渲染、自動章節、片段 keyframe 變更、新網路操作。

## Decisions

### 共用文件與單一互動控制器

新增 studio/markers.rs，UI 狀態只有 selected id、timeline id、rename draft、drag 的 original time/document revision 與暫態 time，不另存真實 marker 清單。發布的 MarkerData 為 id,label,kind,time,selected。從 session 的 authoritative project 核對來源，不用 echo 當作真實 revision。新增 chapter 用目前播放頭 timelineTime、預設本地化 Chapter 標籤，選取 created id。

### 拖曳只提交一次

開始時 flush_commit/end_audition，記錄原 time/timeline/revision，begin_echo；移動以 original time 加 pointer delta，保持抓取偏移，clamp到0，不新增 snapping。預覽只改 echo marker，release 前丟棄 echo，再用 UpdateMarker 提交最終 time；相同 time 不送指令。Escape、pointer cancel、切換 timeline/project、marker 消失或 authoritative revision 變化即取消，不以 undo 撤銷預覽。更動既有 clip 或 keyframe gesture 前也先終止 marker 預覽，避免共用 echo 被錯清除。

### 選取與刪除互斥

點旗標會 pause/seek 至 marker time，清除 clip/transition 選取。點 clip、keyframe 或空白 ruler/時間軸會放棄 marker 選取。Delete/Backspace 在 marker selection 擁有編輯焦點時只送 RemoveMarkers；即使 id 已失效也消耗該事件，不能落到刪 clip。ripple-delete 在此狀態不操作片段。沒有 marker selection 時完全沿用原行為。

### 旗標與同時標記可達

標記列與 scrub ruler、clip-keyframe 菱形分開，不遮既有 hit targets。chapter/note 使用可區分圖示或文字，不只靠顏色。以 time 排序、同時以原插入順序穩定排列；重疊旗標提供數量與 chooser，各項顯示 label/kind/time 並可鍵盤選取。tooltip 顯示完整標籤與時間。UI 捲動範圍可容納最後 marker，但不改文件 timeline.duration 或輸出長度。新增章節有可見按鈕，不只快捷鍵。

### 改名沿用現有輸入慣例

雙擊或 Rename 進入 inline text edit，選取全部文字。Enter/blur 只提交一次，Escape 先標取消再離開焦點，trim 前後空白；空白輸入顯示可理解提示並保留原標籤，沒變不送指令。焦點在輸入框時 Delete、M、Shift+M 不觸發全域編輯；外部 marker 消失或 timeline 切換時取消 draft。

### 保留快捷鍵與自訂綁定

新增 add-marker 動作，預設 shift+m，附加於 ACTIONS 尾端，不改 mute=m。不遷移／覆寫 Preferences.keybinds；若既有 action 自訂 shift+m，舊自訂優先，新動作的 UI label 不誤稱占有該鍵。設定頁可依既有 bind/reset 機制設定新動作。lib.rs 原有 typing()/sheet_open() 防護保持，無專案時按鍵 no-op。

## Implementation Contract

1. MarkerData 對 active timeline 的 label/kind/time/selected 準確，空清單可用，chapter/note 與同時標記都能逐一操作；只讀發布不得改文件。外部或 undo/redo 更新後 UI 從同一份文件重建。
2. Shift+M 與新增按鈕在 playhead=12.5 時新增 chapter at12.5，一次 undo 移除；M 保持 mute；原 split 自訂 Shift+M 時仍 split，新動作不修改偏好。
3. marker at3 拖+2.25 顯示5.25，release 後一次 undo回3；拖到負值落0；click-only／取消／過期拖動不新增 undo，也不覆寫更新後的 marker。project/timeline identity 與 revision 均須核對。
4. 雙擊改名「 Intro 」提交「Intro」一次；空白／Escape 不改原值。移除 selected marker 後其他 clips/markers不動；stale delete不落到clip delete，所有文字輸入狀態維持字元編輯。
5. 沿用 Studio apply 與後端命令，不新增 API/schema。視窗與 API 的專案占用規則不變：跨表面驗收採 save/close/reopen 交接，不假設 API 能同時修改 GUI 已占用專案。
6. 拖曳與 selection reset 必須涵蓋 tabs、新建／開啟／關閉專案、undo/redo、剪輯操作及發布前核對。publish_lanes(&self) 本身不可被當作可寫 reconcile 的位置；在可變狀態事件/refresh seam 處處理。
7. 測試以純互動狀態／既有 editor 模擬確認精確時間、history、輸入提交及失效狀態；隔離視窗確認旗標可見、重疊chooser、drag/cancel/rename/delete、鍵盤防護與scrub/keyframes不受影響。無 screenshots 或人工驗收不得宣稱視覺通過。
8. cargo 從 src，scratch HOME、原 CARGO_HOME、nice19、offline/locked、j4；不下載、不操作真實視窗/專案、不 commit/push。測試可 test-threads=1 避免既知暫存命名衝突。

## Risks / Trade-offs

- 共用 echo 混入其他 gesture → 所有開始/終止路徑明確清理，只清理由 marker 擁有的 echo。
- 新預設鍵搶舊自訂 → 既有自訂優先並加入 resolve/label 測試，不靠 UI 警告補救。
- 同時間旗標遮住彼此 → chooser保證每個id可選，不用改marker time解決版面問題。

## Open Questions

無待決產品問題。使用者已同意保留 M，使用未占用的新預設鍵。
