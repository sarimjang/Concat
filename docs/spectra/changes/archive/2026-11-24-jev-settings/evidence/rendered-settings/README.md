# Jev Settings 軟體渲染複驗（2026-11-22）

來源：`real_widget_secret_lifecycle` 中的 `rendered_adapter_evidence`，實際編譯的 `JevSettings`、正式 `Adapter` 投影、正式英／繁中翻譯與 Slint software renderer。最初十張來源為 scratch `37351`，另四張為 `67124`；最終執行來源見 `../../verification-results.json` 的 `renderSource`。已逐張比較最終輸出與目視版本的 PNG bytes 相同。PNG 僅裁掉 PPM 畫面上下的黑色空白，保留完整元件寬度與內容；沒有重畫文字。

主代理已讀取兩種語言各七張畫面：

- `save-error-restart.png`、`clear-error-restart.png`：可見不含憑證的儲存失敗提示、仍封鎖 AI 請求、failure-disable 不持久化及重啟可能恢復先前設定的說明。
- `unreadable-usage.png`：UTC 月份保留，token／花費顯示 Unknown／未知，生效預算保留為 USD 7。
- `checking-held-responsive.png`：held loopback GET 尚未放行時顯示 Checking／正在檢查；測試另以 Slint timer/frame heartbeat 斷言 UI 執行緒持續前進。
- `check-success-still-off.png`：驗證與模型清單成功，但明示尚未測試推論；AI 權限仍關閉，原有失敗提示未被連線檢查偷偷清除。

- `check-failure.png`：實際 loopback 401 被分類後呈現拒絕已存金鑰的訊息，未顯示回應內的假憑證。
- `budget-validation-error.png`：正式 Adapter 拒絕 NaN、政策不變後，呈現有限且非負預算的驗證訊息。

所有畫面均可見模型、UTC 月份、token、估計花費、實際預算、非供應商帳單／非硬上限，以及搜尋／連線檢查的傳輸範圍。未見缺字或文字裁切。預算輸入欄保留測試前段的 12；這組圖驗證錯誤文字與生效預算 7，不驗證預算草稿欄與 Adapter 的同步，也不是從鍵盤輸入 NaN 的端到端測試。

## 邊界

這是實際元件的軟體渲染證據，不是原生 Settings 視窗截圖。原生 modal 的尺寸、捲動、focus、頁籤點擊與平台鍵盤操作仍未重驗。檢查工作由真實 state/dispatch/loopback 組成，但這組畫面不是從原生 Check 按鈕一路走到正式 completion bridge；不可把它升格為完整 native E2E。

所有憑證均是假測試值；平台剪貼簿為記憶體替身，沒有讀取 OS clipboard。執行與來源雜湊另見本 change 的 follow-up evidence manifest。
