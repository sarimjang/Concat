# 候選短時長政策：隔離實驗結論

## 結論

實驗已完成，足以支持「局部、版本化carry政策＋明確複製接縫＋module取樣範圍」作為修訂提案方向，**不等於政策驗收或產品就緒**。正式規格仍須跨owner修訂與獨立審查，不繼續把完整產品實作塞進spike。

Parent已讀round1/round2 source diff及tests，兩輪皆親自重跑。第二輪最後runner已加set -euo pipefail，避免extract/cd失敗被遮蔽；重跑round2-attempt.5kEOP3，project382、core76及2 doctests通過，runner/summary exit0。599既有source基準檔hash未變。

## 實測支持

- 真Editor SetClipSpeed在prototype-tagged main下，1/60→1/120→1/240，測試中的Text/Layer/rate-valid Video保持在main內，下一主軌片段隨之移動。
- 標記短時長通過tidy、Undo/Redo、磁碟document reopen；non-ripple刪main後仍保留短子片段及v3需求。
- test-only專門duplicate指令完成Text/Layer/Video共9次複製、來源不變、新身份、短gap placement、Undo/Redo及刪main後重開。
- 舊AddTextClip+MatchClip仍拉長，characterization保留；沒有假裝Studio已接上專門路徑。
- module lattice候選通過3370個實際membership-oracle cases；不在兩採樣點之間創造可見影格。沒有實跑export/encoder/audio/mux。

## 精度更正

上一輪duration*speed不變只是邏輯量。實際engine source_duration測得：原16667微秒、2倍速16666微秒、4倍速16668微秒。這是這些fixtures的觀察，**不是通用±1微秒上限，也不是已接受的fidelity容差**。專門複製保持其來源當下engine coverage相等；改速本身不能宣稱bit-exact source coverage。

## 留給正式設計與實作

Studio routing、完整indirect mutation inventory、invalid-state/unknown-feature gates、影片rate fallback、final schema與M2 clock版本、真export origin adapter/audio endpoint/render/mux尚未完整驗證。Prototype extra標記與CannotMerge暫代error不進正式介面。普通控制組及既有project/core suites通過，不代表所有ordinary操作都被窮舉。

## 證據與重跑

- round1/：保留複製失敗與原候選patch/logs。
- round2/：專門duplicate接縫、engine量測失敗過程、修正後assertions、全suite輸出及parent核對。
- 可重跑的完整workspace仍在 `/private/tmp/concat-candidate-spike.2z85kp`：`bash /private/tmp/concat-candidate-spike.2z85kp/run.sh`。

這裡是證據包，不是獨立portable runner；harness含absolute scratch include paths，重建需保存的baseline/diff與對應workspace並核對hash。不得直接在repo產品src執行patch。沒有commit/push或產品碼修改。
