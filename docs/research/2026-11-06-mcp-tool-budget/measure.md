# MCP 工具清單量測（2026-11-06，concat-egy.16）

## 怎麼量

- 來源：headless `concat --mcp headless` 的 `tools/list`，在暫存 HOME 下執行。`dump_tools.py <binary> <out.json> [<edit-schemas.json>]` 存下清單；給第三個路徑時，再對 `edit_apply` 列出的每個 `op` 呼叫一次 `edit_schema`，存下結果。
- 長度：每個工具項目寫成壓縮 JSON 的 UTF-8 bytes，與 `the_tool_list_fits_an_agents_context`（`src/crates/concat-mcp/src/schema.rs`）的 `tool.to_string().len()` 相同。改動前的總長 187,808 與 bd 上 2026-11-06 的實測值一致，表示量的是同一個東西。
- Token：**估計值**，bytes / 3.5。環境裡沒有 tokenizer（沒有 `tiktoken`、`anthropic` 套件，也沒有 API key 可呼叫 token counting）。JSON 的標點多，實際 token 數可能比估計多；確認方法是用 Anthropic 的 count_tokens API 對同一份 `tools-*.json` 計數。
- 重複子樹：`measure.py` 把每個工具 schema 裡大小 ≥ 400 bytes 的子物件寫成 canonical JSON（鍵排序）後取 SHA-1 計數。「多出」= (份數 − 1) × 單份大小。
- 重現：

```bash
B=src/target/quick/concat   # 改動前用 main 的建置，改動後用本分支的建置
D=docs/research/2026-11-06-mcp-tool-budget
python3 $D/dump_tools.py $B $D/tools-after.json $D/edit-schemas.json
python3 $D/measure.py $D/tools-before.json
python3 $D/prototype.py $D/tools-before.json
python3 $D/coverage.py $D/tools-before.json $D/tools-after.json $D/edit-schemas.json
```

`tools-before.json` 是 main（3b9ad246）的 quick 建置 dump 的快照，`tools-after.json` 與 `edit-schemas.json` 是本分支建置的 dump。

## 改動前

### 每個工具

55 tools, total 187,808 bytes, ~53,659 tokens (est.)

| tool | bytes | ~tokens |
|---|---:|---:|
| edit_apply | 67,046 | 19,156 |
| clip_update | 27,756 | 7,930 |
| title_add | 9,901 | 2,829 |
| captions_add | 9,901 | 2,829 |
| export_start | 4,283 | 1,224 |
| export_queue | 3,905 | 1,116 |
| project_create | 3,085 | 881 |
| title_style_words | 2,917 | 833 |
| clip_mask | 2,912 | 832 |
| keyframe_set | 2,523 | 721 |
| clip_stabilize | 2,437 | 696 |
| transcription_start | 2,386 | 682 |
| effect_layer_add | 2,300 | 657 |
| project_set_video | 2,274 | 650 |
| timeline_background | 2,089 | 597 |
| clip_trim | 2,064 | 590 |
| timeline_map_source | 1,843 | 527 |
| clip_speed | 1,798 | 514 |
| keyframe_clear | 1,733 | 495 |
| clip_transform | 1,656 | 473 |
| clips_add_sequence | 1,645 | 470 |
| clip_frame | 1,641 | 469 |
| effect_key_set | 1,552 | 443 |
| effects_list | 1,546 | 442 |
| preview_frame | 1,394 | 398 |
| clip_add | 1,386 | 396 |
| jev_status | 1,351 | 386 |
| transcription_wait | 1,328 | 379 |
| template_instantiate | 1,290 | 369 |
| clips_move | 1,211 | 346 |
| marker_add | 1,189 | 340 |
| clips_remove | 1,180 | 337 |
| title_clear_word_styles | 1,133 | 324 |
| timeline_linkage | 1,064 | 304 |
| export_wait | 973 | 278 |
| clips_split | 963 | 275 |
| export_status | 914 | 261 |
| transcription_cancel | 783 | 224 |
| timeline_read | 782 | 223 |
| concat_version | 777 | 222 |
| media_import | 769 | 220 |
| export_cancel | 746 | 213 |
| timeline_chapters | 724 | 207 |
| track_add | 712 | 203 |
| transcription_models | 686 | 196 |
| project_open | 645 | 184 |
| project_close | 630 | 180 |
| project_save | 625 | 179 |
| export_list | 556 | 159 |
| media_probe | 544 | 155 |
| project_get | 528 | 151 |
| project_list | 509 | 145 |
| edit_undo | 418 | 119 |
| template_list | 403 | 115 |
| edit_redo | 402 | 115 |

### edit_apply 的組成

`edit_apply` 的 schema 沒有重複展開。它在 `$defs` 裡把整套編輯詞彙每個型別各放一次：`Command`（59 個指令）30,362 bytes，加上 45 個被引用的型別約 35,470 bytes。所有說明都已被 `compact()` 截成第一句。所以它大，是因為它一次帶著全部 59 個指令，不是因為重複。


inputSchema 66,273; $defs 65,832 in 46 types

| $def | bytes |
|---|---:|
| Command | 30,362 |
| TextStyle | 3,533 |
| ClipPatch | 3,089 |
| ShapeStyle | 2,632 |
| NewMedia | 1,814 |
| ClipMask | 1,310 |
| TextRun | 1,256 |
| ShapeKind | 1,134 |
| Background | 1,114 |
| RunStyle | 1,064 |
| VideoSettings | 1,059 |
| KeyProperty | 996 |
| ChapterOverlayStyle | 935 |
| AudioTrack | 828 |
| Stabilize | 794 |
| AppliedFilter | 735 |
| Stroke | 722 |
| Cutout | 699 |
| TextAlign | 668 |
| MaskShape | 642 |
| ShapeShadow | 622 |
| SpeedPoint | 585 |
| ShapeGradient | 518 |
| ParamKey | 478 |
| Transition | 477 |

Command has 59 ops. Largest:

| op | bytes |
|---|---:|
| setClipMaskRect | 1,146 |
| addTextClip | 1,070 |
| setClipTransform | 1,034 |
| replaceClipMedia | 1,010 |
| addChapterOverlayClip | 996 |
| addShapeClip | 980 |
| addLayerClip | 940 |
| addTransitionClip | 922 |
| setEffectKey | 782 |
| addClipsInSequence | 781 |
| setClipSpeed | 734 |
| styleTextRange | 703 |

### 跨工具的重複子樹

重複主要在 `clip_update`、`title_add`、`captions_add` 之間：三者各自完整展開 `TextStyle`（每份 7,091 bytes）。MCP 的每個工具 schema 各自獨立，`$ref` 不能跨工具指向另一個工具的 `$defs`，所以這些重複無法在 schema 內消除。工具內部的重複只有 `clip_update` 的 `filters` 與 `videoEffects`（各 1,728 bytes）等少數幾處。


| copies | bytes each | excess | first two places |
|---:|---:|---:|---|
| 3 | 7,091 | 14,182 | `clip_update/properties/patch/properties/text/anyOf/0/properties`, `title_add/properties/style/anyOf/0/properties` |
| 2 | 7,462 | 7,462 | `clip_update/properties/patch/properties/text/anyOf/0`, `title_add/properties/style/anyOf/0` |
| 3 | 2,052 | 4,104 | `clip_update/properties/patch/properties/text/anyOf/0/properties/runs`, `title_add/properties/style/anyOf/0/properties/runs` |
| 3 | 1,693 | 3,386 | `clip_update/properties/patch/properties/text/anyOf/0/properties/runs/items`, `title_add/properties/style/anyOf/0/properties/runs/items` |
| 3 | 1,202 | 2,404 | `clip_update/properties/patch/properties/text/anyOf/0/properties/runs/items/properties`, `title_add/properties/style/anyOf/0/properties/runs/items/properties` |
| 2 | 1,825 | 1,825 | `clip_update/properties/patch/properties/mask/anyOf/0/properties`, `clip_mask/properties/mask/properties` |
| 2 | 1,728 | 1,728 | `clip_update/properties/patch/properties/filters/items`, `clip_update/properties/patch/properties/videoEffects/items` |
| 2 | 1,563 | 1,563 | `project_create/properties/video/anyOf/0/properties`, `project_set_video/properties/video/properties` |
| 2 | 1,450 | 1,450 | `clip_update/properties/patch/properties/filters/items/properties`, `clip_update/properties/patch/properties/videoEffects/items/properties` |
| 3 | 513 | 1,026 | `clip_update/properties/patch/properties/text/anyOf/0/properties/align`, `title_add/properties/style/anyOf/0/properties/align` |
| 3 | 498 | 996 | `clip_update/properties/patch/properties/text/anyOf/0/properties/textCase`, `title_add/properties/style/anyOf/0/properties/textCase` |
| 2 | 903 | 903 | `clip_update/properties/patch/properties/filters/items/properties/keys`, `clip_update/properties/patch/properties/videoEffects/items/properties/keys` |

## 原型比較

`prototype.py` 在改動前的快照上模擬每個方案，量出總長（實作前的估算，(b) 的實作後實測見下一節）。

| candidate | total bytes | saved | largest tool |
|---|---:|---:|---|
| before | 187,808 | 0 | edit_apply 67,046 |
| (a) $defs within each tool | 185,650 | 2,158 | edit_apply 66,882 |
| (b) edit_apply index + edit_schema | 131,070 | 56,738 | clip_update 27,756 |
| (c) clip_update defers to edit_schema | 104,736 | 83,072 | title_add 9,901 |
| (a)+(b) | 129,076 | 58,732 | clip_update 25,762 |

- (a) 在每個工具內，把出現兩次以上、≥ 200 bytes 的子樹移到 `$defs`，以 `$ref` 指向：只省 2,158 bytes（1.1%）。`edit_apply` 本來就這樣做；其他工具內部的重複很少，跨工具的重複搬不動。
- (b) `edit_apply` 只列 `op` 名稱與一句摘要，完整 schema 改由新工具 `edit_schema {op}` 查詢：省 56,738 bytes。
- (c) 在 (b) 之上，再讓 `clip_update` 的 `patch` 只留欄位名稱，欄位 schema 改由 `edit_schema updateClip` 查：再省 26,334 bytes。
- (a)+(b)：比 (b) 多省 1,994 bytes。

## 改動後（實作 (b)，headless 實測）

| tool | before | after | change |
|---|---:|---:|---:|
| edit_apply | 67,046 | 8,952 | -58,094 |
| clip_update | 27,756 | 27,756 | +0 |
| captions_add | 9,901 | 9,901 | +0 |
| title_add | 9,901 | 9,901 | +0 |
| export_start | 4,283 | 4,283 | +0 |
| export_queue | 3,905 | 3,905 | +0 |
| project_create | 3,085 | 3,085 | +0 |
| title_style_words | 2,917 | 2,917 | +0 |
| clip_mask | 2,912 | 2,912 | +0 |
| keyframe_set | 2,523 | 2,523 | +0 |
| clip_stabilize | 2,437 | 2,437 | +0 |
| transcription_start | 2,386 | 2,386 | +0 |
| effect_layer_add | 2,300 | 2,300 | +0 |
| project_set_video | 2,274 | 2,274 | +0 |
| timeline_background | 2,089 | 2,089 | +0 |
| clip_trim | 2,064 | 2,064 | +0 |
| timeline_map_source | 1,843 | 1,843 | +0 |
| clip_speed | 1,798 | 1,798 | +0 |
| keyframe_clear | 1,733 | 1,733 | +0 |
| edit_schema | — | 1,669 |  |
| clip_transform | 1,656 | 1,656 | +0 |
| clips_add_sequence | 1,645 | 1,645 | +0 |
| clip_frame | 1,641 | 1,641 | +0 |
| effect_key_set | 1,552 | 1,552 | +0 |
| effects_list | 1,546 | 1,546 | +0 |
| preview_frame | 1,394 | 1,394 | +0 |
| clip_add | 1,386 | 1,386 | +0 |
| jev_status | 1,351 | 1,351 | +0 |
| transcription_wait | 1,328 | 1,328 | +0 |
| template_instantiate | 1,290 | 1,290 | +0 |
| clips_move | 1,211 | 1,211 | +0 |
| marker_add | 1,189 | 1,189 | +0 |
| clips_remove | 1,180 | 1,180 | +0 |
| title_clear_word_styles | 1,133 | 1,133 | +0 |
| timeline_linkage | 1,064 | 1,064 | +0 |
| export_wait | 973 | 973 | +0 |
| clips_split | 963 | 963 | +0 |
| export_status | 914 | 914 | +0 |
| transcription_cancel | 783 | 783 | +0 |
| timeline_read | 782 | 782 | +0 |
| concat_version | 777 | 777 | +0 |
| media_import | 769 | 769 | +0 |
| export_cancel | 746 | 746 | +0 |
| timeline_chapters | 724 | 724 | +0 |
| track_add | 712 | 712 | +0 |
| transcription_models | 686 | 686 | +0 |
| project_open | 645 | 645 | +0 |
| project_close | 630 | 630 | +0 |
| project_save | 625 | 625 | +0 |
| export_list | 556 | 556 | +0 |
| media_probe | 544 | 544 | +0 |
| project_get | 528 | 528 | +0 |
| project_list | 509 | 509 | +0 |
| edit_undo | 418 | 418 | +0 |
| template_list | 403 | 403 | +0 |
| edit_redo | 402 | 402 | +0 |
| **total** | 187,808 | 131,383 | -56,425 |

其餘 54 個工具的長度與改動前逐一相同（上表 change 為 +0）。`edit_apply` 第一版實測 9,155 bytes（總長 131,586），`command` 的說明照抄 API 對該欄位與 `Command` 型別的說明。驗收後的修正（design「驗收後的修正」）把 `command` 的說明換成本 server 自己的一句、在 `edit_apply` 的第二句指向 `edit_schema`，`edit_apply` 變成 8,952 bytes，總長 131,383。

`edit_schema` 的回傳（按需，不在清單裡）：最大的是 `updateClip` 27,458 bytes、`addTextClip` 9,652、`batch` 8,246、`addShapeClip` 7,776，最小的是 `addTimeline` 234；59 個合計 134,350（第一版 `batch` 8,466、合計 134,570）。一個 session 只會查它用到的指令。

## 資訊有沒有流失

`coverage.py` 逐個指令比對：改動前 `edit_apply` 的 `$defs.Command` 每個變體，沿著每條 property 名稱路徑（兩邊都展開 `$ref`，`batch` 的 `Command` 只記名稱），比對同名 `op` 的 `edit_schema` 回傳裡同一條路徑上的 property、type、required，以及說明（空白壓成一個空格後，舊說明須為該路徑某段新說明的子字串）。別的指令有同名欄位不算數。`edit_apply` 的 `path` 須不變。`command` 本身與 `$defs.Command` 的說明不比對：它們改由本 server 自己寫（design「驗收後的修正」）。`clip_update` 照舊，名稱與說明在改動後任何地方找得到即可：

```text
edit_apply: 59 ops, 643 paths, 838 descriptions compared op by op; missing 0
clip_update: 94 property names, 166 descriptions; missing 0 names, 0 descriptions
```

故意改壞一份：從 `edit-schemas.json` 的 `setClipSpeed` 刪掉 `clipId`（另有 22 個指令也有 `clipId`），逐 op 的比對失敗（exit 1）：

```text
edit_apply: 59 ops, 643 paths, 838 descriptions compared op by op; missing 1
  MISSING setClipSpeed /clipId: gone
clip_update: 94 property names, 166 descriptions; missing 0 names, 0 descriptions
```

同一份資料給第一版混在一起比的 `coverage.py`（commit 7cb28fd3），它只報出被刻意改寫的兩段 `command`／`Command` 說明，沒有抓到 `clipId`。改動前 `edit_apply` 的說明是截成第一句的版本，`edit_schema` 回傳的是 API 的完整說明，所以舊字串是新字串的子字串。Rust 測試 `no_name_or_description_of_the_whole_vocabulary_is_lost`（`schema.rs`）在每次 `cargo test` 逐個指令做同一項比對，對象是 `Schemas::method("edit.apply")` 產生的整套詞彙；`a_field_one_command_lost_is_caught_though_others_have_it` 證明它抓得到只在一個指令消失的欄位。
