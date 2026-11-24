# M4 repair round2 — final recheck pending

原2C已由critic判定解除；剩4W本輪修訂：
- Mandatory line break封頂candidate enumeration，U+2028保留paragraph context；clip/error也不越過forced boundary。
- Paragraph bidi/base/script/Common-Inherited assignments只建一次；candidate slice後套line-level rules，不以較短文字重選鄰居。
- Paint-bearing contiguous glyph、advance-only positioned span、source-only mapping三分；空白visualSlot/tie固定，control不捏造unit。
- Emoji counterfactual只bypass sequence-class admission；same face/axes/context/budgets，ordered glyph selection排除input/cluster offsets，失敗是missing proof而非成功差異。

兩輪實質修訂額度已用；若仍有實質blockers，停下呈報。新fixtures仍planned，無runtime驗證。
