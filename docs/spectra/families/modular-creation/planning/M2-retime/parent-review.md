# Parent integration — M2 retime revision

已完整讀A/B/C（acd2e1ed-ad52-4dc、380dd74e-d8e0-45e、6608498d-0303-4c2）。非投票採用；以下是parent選擇，尚待freshcritic。

| 問題 | 選擇與理由 |
|---|---|
| 時間模型 | A/B/C一致的contentSpan與playbackDuration分離；speed為caller秒→content秒，曲線不偷偷mean-normalize，D=L/mean。用core consumed/inverse。 |
| nested | B明示caller-relative公式，採父先子後、inverse反序；M1compound.call@1無新欄位且透明繼承clock；新timedCall descriptor另定child clock。 |
| 版本 | A/B/C要求保留v1語意；不強迫交付未曾發布的old temporal profile renderer。保留historical contract可讀/明示unsupported，v2用新phase/video/default descriptors，轉換必新digest。M1七nodes不改。 |
| 取樣 | 採B/C native PTS半開區間與terminal end，支援不同FPS/VFR/repeat/drop；不把nominal-index ReaderPool當exact。 |
| 非線性carry | 採三者的F_old∘H_inverse，不採現有媒體mean-rate比例fallback、不warp內部keys兩次。 |
| 最短長度/rounded endpoints | B指出main floor也會破壞coverage bijection；使用continuous before/after source map及明示endpoint-envelope normalization，再把restricted transport正規化至legacy carried bounds。保留legacy外觀範圍，但對該特殊case明示不能承諾未調整的事件時刻。不得反轉rounded Retime.at或用None→end fallback。須critic特別審查這個新增module adapter，不借機改普通片段。 |
| 安全/資源 | C補充discarded decode work、GOP距離/reorder buffers、noninterruptible draining；decoded-frame cache與composition pixel cache分開。 |
| 改時長 | C的setPlaybackDuration是明示rescale速度、保留content；setContentSpan是另一intent。超出primitive speed範圍不暗clamp，可用合法composition表示，但仍有限度/數值guard。 |

拒絕：只改duration/平均速度、把maps擬合成有限knots、bake graph、全域改time-grid、默默重新解釋v1 profile。M3原critic C2/W1–W5仍需單獨修；此revision不宣稱已解。

Parent查核了core/retime.rs的實際Hermite、monotone修整、inverse最多64次consumed、bracket<1e-15與停止收縮規則。規劃不等於程式數值驗證；所有執行tests仍unchecked。
