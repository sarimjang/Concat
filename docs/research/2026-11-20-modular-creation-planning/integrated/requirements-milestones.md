# Family target → milestone 分配

這六份candidate specs描述完整family終點。**不得把整份target spec當成M0、M1或M2已完成的delta歸檔。** 正式子change只寫自己可完整驗收的requirement；尚未交付的操作不列為可用能力。下表的首次完整交付是承諾全段SHALL的時間，不是開始寫程式的時間。

| Capability / exact Requirement | 首次完整交付 | 前期有界子集／後繼 |
|---|---|---|
| document-authority / Attached authoritative session identity | M0 | 後繼若改契約另申請owner |
| document-authority / Atomic scoped staged commit | M0 | M0 agent命令明限opacity UpdateClip/RemoveClips/Batch；後續以已驗證commands擴充，不放行任意操作 |
| document-authority / Same-epoch idempotent operation receipts | M0 | 包含最小outcome-read；不承諾跨restart |
| document-authority / Dispatch-wide delegated access and outcome visibility | M0 | 真transport principals、全dispatch/event/artifact default-deny |
| document-authority / Ordered cancellation and bounded undo | M0 | 分operation cancel/task revoke；top-receipt undo |
| creation-modules / Canonical typed reusable definitions | M1 | typed authoring/publish/round-trip，不宣稱已可渲染；M2提供visual evaluation |
| creation-modules / Pinned instances and explicit lifecycle | M3 | M1只有definition versions；不能提前宣稱instances/upgrade/detach |
| creation-modules / Explicit parameters and faithful bindings | M3 | M1另立definition-parameter schema子requirement；M3完整instance/duration行為 |
| creation-modules / Portable authorized resources | M3 | M1另立standalone package pins/import授權子requirement；M3涵蓋Project與legacy bundle |
| creation-modules / Strict canonical payload and safe packaging | M1 | standalone graph/package嚴格驗證；M3新增Project-reader整合負例 |
| creation-modules / Version-gated preservation | M3 | writer開放前required-version/retained-reader測試與owner核可 |
| composition-evaluation / Semantics-preserving compilation | M2 | 最小isolated Picture與supported primitives必須真的工作 |
| composition-evaluation / Explicit time and coordinate context | M2 | initial aligned profile；M3加timeline instance接線 |
| composition-evaluation / Initial nested temporal and spatial profile | M2 | compound不帶獨立duration；固定surface/placement/stagger oracle |
| composition-evaluation / Bounded evaluation and disposable caches | M2 | M3加入project-instance回歸；M4必要時取得owner擴充 |
| module-authoring / Discovery and complete supported lifecycle | M3 | M1正式delta用更窄的definition/draft/publish能力，M2追加preview；禁止原樣歸檔完整target |
| module-authoring / Private immutable draft authoring | M1 | 第一次交付即有scope、exact digest、dedup與取消 |
| module-authoring / Bounded schema discovery | M1 | 每後續surface增量都要過同budget |
| module-authoring / One editable source | M3 | M1先有bounded drafts，M2有source map；M3才宣稱GUI instance寫回 |
| creation-typography / Independent content layout style and motion | M4 | M2可用既有whole-title node，但不宣稱完成此契約 |
| creation-typography / Shaping-aware animation units | M4 | 不以WordRect或獨立codepoint圖片提前結案 |
| creation-typography / Versioned style packages | M4 | 早期module package可裝既有style，M4交付完整text-motion能力 |
| agent-execution / Optional authorized executor | M5 | 先核可executor信任／egress；M0 grants不等於已完成worker執行 |
| agent-execution / Enforced worker tool and credential boundary | M5 | 不合格adapter不能用prompt承諾冒充 |
| agent-execution / Scoped dependent task admission | M5 | 重用M0授权；host registry不進Project |
| agent-execution / Cancellation expiry and mode changes | M5 | 重用task revoke；資源等實際工作結束才釋放 |
| agent-execution / Semantic non-authoritative presence | M5 | authenticated own-task publisher與visibility-filtered訂閱 |
| agent-execution / Honest acceleration evidence | M5 | overlap與等品質端到端加速分別驗證 |

## Child delta 產生規則

- M1的「definition-parameter schema」「standalone package resources」等窄requirements必須在正式M1中有完整English SHALL/scenarios；它們不是拿完整M3 target加一句future來替代。
- M3可以MODIFY前述已archive的窄requirements或新增明確instance requirements；需完整MODIFIED blocks與owner交接，不重寫歷史完成描述。
- M0 agent command whitelist的擴張仍由authority驗證schema、scope與diff；若後續需求改動M0的規範保證，不得只reference，須取得document-authority後繼owner。
- Exact evaluation/permission/package negative tests是里程碑gate；文件數量或API名字存在不等於能力交付。
