## Why

目前視窗與API各持Session，傳輸雖序列化請求，仍缺caller身分、共享GUI文件的原子版本提交及安全重試。先建立這個有界接縫，後續模組創作與可選多agent才能沿用同一權威，而不是複製文件或解除ProjectLock。

## What Changes

- 新增受認證的document handle、sessionEpoch、documentRevision與caller-bound grants。
- 新增scoped read、server prepare、atomic submit、最小operation receipt/lookup、cancel/task revoke及保守receipt undo。
- Delegated principal在所有RPC、事件與artifact路徑default-deny；授權早於非同步前置分支。
- M0共享提交僅支援opacity-only UpdateClip、具delete/ripple權限的RemoveClips及有界Batch；GUI原有能力不縮減。
- 保留既有project.open、ProjectLock、trusted-owner/headless行為；新介面只追加，不改既有wire項目。

## Owns

- document-authority

## References

- project-ownership
- clip-timing
- keyframes
- mcp-tool-surface

## Non-goals

模組引擎、draft store、worker/executor啟動、視覺節點介面、任意命令共享提交、細粒度補償undo、跨crash exactly-once。不得變更Jev或把規劃授權視為實作授權。

## Capabilities

### New Capabilities

- `document-authority`: authenticated shared-session access、版本／scope原子提交及同epoch結果對帳。

### Modified Capabilities

無；既有ownership及legacy工具語意保留，新行為由document-authority定義。

## Impact

- src/crates/concat-server/src/json.rs、src/crates/concat-server/src/grpc.rs、src/crates/concat-server/src/hub.rs：認證上下文、授權及回覆／事件。
- src/crates/concat-host/src/session.rs、src/crates/concat-project/src/editor.rs：公開版本、staging/history/receipt安裝。
- src/crates/concat/src/host.rs、src/crates/concat/src/studio/edit.rs、src/crates/concat/src/studio/text.rs：真GUI Session與interaction／呈現接線。
- src/crates/concat-api/src/message.rs、src/crates/concat-api/src/lib.rs、src/crates/concat-mcp/src/tools.rs：append-only契約與精簡MCP入口。

本輪按BOUNDARIES e9免規劃同步、先propose/park；apply仍需另行授權與前置檢查。共同基準為docs/spectra/families/modular-creation/contract-v3.md。
