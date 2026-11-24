## 1. 共用容差與引擎接線

- [x] 1.1 落實 KEY_EPSILON identifies the same key（歸檔更名 Half-frame tolerance identifies the same key）與「顯式 KeyTolerance 與唯一比較規則」「先擴充再搬移呼叫端」：在 src/crates/concat-project/src/model.rs 新增明確context型別及帶容差的Clip/AppliedFilter查詢、set/clear/write/rewindow/absorb variants；舊簽名暫時轉接。先用四列FPS/10000秒矩陣、half boundary、nearest/tie、invalid exact-only、clip/effect parity測試取得行為失敗，再實作通過；不改wire儲存或SpeedPoint。
- [x] 1.2 [after: 1.1] 落實 setClipKey command、Clearing clip keys、Effect parameter keys、Keys re-anchored by trim, split, freeze and merge but not by speed 與「正確時長與不變的儲存」的命令部分：更新 properties.rs 的key/framing呼叫、clips.rs 的trim/split/freeze/merge、commands/chapter_overlay.rs 的裁尾，從timeline取f64 FPS與old/target duration。驗證10000秒相鄰一幀、半幀內替換/清除、effect同規則、rewindow邊界與Undo/Redo；保持公開JSON/schema及非有限拒絕不變。
- [x] 1.3 [after: 1.1] 落實 Document reading tidies keys 的密集key保護：在 src/crates/concat-project/src/editor.rs 將legacy mask升級與互動set_key分離，保留既有參數轉換並直接排序；於doc/editor測試current與legacy密集key的數量、at/value/ease保存重開一致。不得加距離去重或文件遷移；測試先失敗再通過。

## 2. 視窗一致性與舊介面移除

- [x] 2.1 [after: 1.2, 1.3] 落實 Window key editing shares precise timeline tolerance 與「GUI 與命令使用同一身份」：在 studio.rs/keyframes.rs/chains.rs 及相關 inspector/stage/menus helpers 傳入同一context，f32僅繪圖、事件回查原始f64；key-diff exact-first一對一匹配並先staged replay，無法忠實表達時拒絕整批且不丟key。測試key/editor/ease/stepping/moves、f32碰撞、GUI/API一致與batch重播結果或原子拒絕。
- [x] 2.2 [after: 2.1] 移除 KEY_EPSILON 及舊無context轉接簽名，更新所有相關呼叫與測試fixture；rg搜尋確認沒有舊0.002 key判斷漏網，SpeedPoint原epsilon不改。執行concat-project與concat測試、含schema的編譯及cargo check；每階段保持可建置，禁止全樹無關格式化。

- [x] 2.3 [after: 2.2] 補償已完成2.1後的實機精度缺口，落實「GUI 導航時間保留到 f64」：將權威Studio.playhead、精確seek/place_in/preview時間及屬性評估保持f64，只在Slint繪圖邊界縮小；實際時間碼元件不得將frame count經f32秒數來回格式化，輸入與幀步進同樣保留精度。先加入5000秒下一幀的行為失敗測試，再核對01:23:20:01、Scale200及FrameSpec原始時間，包含來源/播放/scrub/marker與rational FPS回歸，cargo check通過；不改儲存/API格式。

## 3. 整合驗收

- [x] 3.1 [after: 2.3] 以verify-concat隔離引擎建立10000秒文字clip與效果key，核對一幀相鄰keys可共存、精確清除/Undo/保存重開；用最新隔離GUI驗證長片key選取/步進/ease與既有marker操作不受影響。跑workspace tests及cargo check，Spectra verify/review對照所有examples，保存命令、退出碼與未驗證限制；不輸出整段長片、不操作真實專案、不commit/push。
