## Why

Agent需要從typed primitives建立可再次組合的模組，而不是重送clip清單或選固定模板。M1先建立嚴格資料核心、私有不可變草稿與可信發布，避免現有tolerant Project reader將壞graph改成另一份作品。

## What Changes

- 新增canonical definition、registry、typed ports/bindings、ordered outputs及pinned closure驗證。
- 新增private immutable workspace snapshots、read/copy授權、exact validate/publish與M0式namespace receipts。
- 新增bounded non-executable package、固定asset/font-face身份與單一可見性發布。
- MCP提供generic authoring與按需schema，不依賴recipe ID；清楚區分authorable與不可用的evaluation/instance能力。

## Owns

- creation-modules
- module-authoring（僅definition/draft/schema/publish子集）

## References

- document-authority
- mcp-tool-surface
- templates

## Non-goals

Project module writer/instances、preview/render、字形動畫、executor、素材生成或下載、mutable workspace aliases、published delete API、legacy template/FillSlot變更。M0是planned predecessor，不是已可呼叫的實作。

## Capabilities

### New Capabilities

- `creation-modules`: strict definitions、型別與closure、可攜resource/package契約。
- `module-authoring`: private workspace、generic創作、exact publication及授權lifecycle。

### Modified Capabilities

無；M0僅reference，legacy templates不變。

## Impact

建議新增 src/crates/concat-project/src/modules.rs、src/crates/concat-host/src/module_workspace.rs、src/crates/concat-host/src/module_store.rs。追加 src/crates/concat-api/src/message.rs、src/crates/concat-mcp/src/tools.rs、src/crates/concat-mcp/src/schema.rs 的有限表面，重用M0 principal/control/receipt接縫。

規劃可依BOUNDARIES e9提前park；apply須shared-document-authority archive及實際介面drift確認。共用contract-v1，不擴大同步或實作授權。
