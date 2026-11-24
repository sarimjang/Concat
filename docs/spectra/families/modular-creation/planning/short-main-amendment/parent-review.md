# Parent integration — evidence-led amendment (not accepted policy)

已完整讀A/B/C與兩輪spike；另由parent執行初始Rational probe，並讀取/親自重跑full-envelope Rust＋Python Fraction比較。此次不再把新rational公式當成浮點spike已驗證。

## Measured foundation

- 2332 envelope／139920 membership checks與arbitrary-precision oracle一致；matrix內checked i128沒有失敗。
- 五個輸入全可存i64時仍有8個最終placement/duration無法窄化、18個僅衍生end無法窄化。因此不能只刪掉end窄化檢查便稱修復。
- Exact1/240與Dec(float1/240)的半開區間membership不同；不接受guess rational recovery或以「誤差很小」免去語意說明。
- i128 matrix成功不是任意值安全、不是codec/renderer驗收；現存core i64與真export仍需明示adapter。

## Integrated direction to specify/review

1. 保留M0/M1；M2舊hashed records/數值語意凍結，新envelope/transport policy另版本，M3有受影響ordinary timing feature。普通未採feature的專案不變。
2. 採checked rational containment，避免parent duration小於floor仍越界。新policy明示用數學1/60作floor reference，而非假裝與legacy shortest-decimal完全相同；兩種floor實測630 paired outputs不同，不能silent替換。
3. 新時間表示候選為bounded signed128 numerator/positive128 denominator canonical decimal strings；針對新schema，保留old i64 wire。暫不採無界BigInt，也不改全域concat-core Rational。所有算術仍checked/reduced，溢位顯式拒絕；此寬度涵蓋實測matrix，尚未證明所有後續operations。
4. 保留輸入已知的精確rational provenance；不能把decimal-derived資料猜回frame fraction。新constant-rate record若輸入為明示rational span/rate，duration須由rational除法導出，而非先float再Dec；curve與舊numeric版本的相容界線須在新契約說清楚，不能一併偷改。
5. 採A/C較窄mutation範圍：每個affected route需明示adapter或原子拒絕，不採B對所有merge/freeze/trim自動承諾支援；module trim/split/reverse/freeze仍不新增。
6. Retained feature跨main刪除、duplicate/paste、inactive timelines及templates保持；新增typed schema而非prototype extra。Legacy-style duplicate必分流，不改generic MatchClip語意。
7. Adopted普通Video/Audio仍保留rate-invalid fallback並標not-carried，不保證其contained；carried Module不走這個fallback。Logical/engine/decoded coverage分開；實測±1µs不是普遍容差。
8. Mixed extent含module及retained-timing ordinary clips；普通未feature contribution不變，shared actual sample/origin adapter提供同一local video/audio終點。Export-pipeline若有normative改動需明列有限owner，不透過reference偷改。真encoder/audio/mux仍未驗。

## Pending technical check before official artifact rewrite

新的Time128 codec與舊core i64 boundary、old/new record引用/hash、constant/curve derived duration版本及精確membership必有closed契約；先做有界read-only seam check，不另展開產品實作。BOUNDARIES/contract與M2/M3正式修改仍待此整合完成，不能將此稿稱為已核可的新政策。
