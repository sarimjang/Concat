# Jev follow-up 收尾證據

最終 capture/check 保存於本 checkout 的 `.spectra/evidence/jev-settings/scope-final.json` 與 `scope-check.json`，不依賴 `/private/tmp`。`.spectra/` 是既有 gitignore 路徑，這兩檔不隨 Git clone 傳播；換 checkout 後應重新 capture/check。

第一次嘗試把 capture 放在本目錄，寫入自身使工作樹 scope identity 改變，check 明確失敗；該失效版本保留為 `scope-stale-self-write.json`，不是完成證據。最終改用既有 ignored metadata 目錄，仍須實際 check 通過。這些紀錄不授予 archive/commit/push 權限。

執行記錄在 `../../spectra/changes/jev-settings/evidence/gates/`，包括原樣保存的 `run-gates-as-executed.sh`、log 與 exit code；analyze/validate JSON 在上一層 evidence。腳本記錄了當時的絕對工作目錄、隔離 HOME/TMPDIR、既有 Cargo/Rustup/Skia/ORT cache 與 sandbox。重跑前須選新的 scratch 路徑並準備相同本機依賴，不應把舊目錄當成可覆寫的空間；沒有下載依賴或 provider 授權。

## 測試計數

959 是頂層 package/target 測試案例數，不是959個互不重疊的行為契約：related 882、MCP lib 76、單獨 MCP status e2e 1。related 指令不含 concat-mcp；MCP lib 與 e2e 是不同 targets。

`related-tests.log` 另有兩行「1 passed /376 filtered out」的 nested child 摘要：

- `jev_routing_tests::existing_non_ascii_query_waits_for_fresh_intent`
- `jev_routing_tests::no_automatic_transmission_from_mutations_or_publish`

這兩個案例已各計入外層 concat lib 的377 passed，所以沒有再加兩次。忽略7項，先前額外重複跑的八-worker測試也未加進959。完整 `Running`／`Doc-tests` 邊界可在保存的log核對。

原生 focus／modal／OS輸入未完成；完整驗收仍待使用者處置，兩個 Beads 保持 in_progress。
