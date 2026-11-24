# M4 repair round1 — recheck pending

原2C/6W修訂，尚未宣稱resolved。

- C1：typography-metrics-v1指定hhea/UPEM precedence、variation一致、fallback line metrics、empty lines、baseline/pitch、advance+ink hull對齊與unit advance box/pivot；負bearing用明示hull inset，不借legacy overscan。
- C2：distinct/reserved injection IDs、caller collision拒絕、完整domain subset、零unit仍驗證、explicit phase可超[0,1]但需bounded、Curve static keys防phase污染；兩Curve版本在body都要explicit phase wiring，不改M2預設。
- W1：resolvedLayoutDigest含resolved faces/完整axes/全部algo-data fingerprints，進unit與range anchor identity。
- W2/W3：paragraph與forced-line分流（2028不重設bidi）、neutral auto LTR；tabs/VT/FF/SHY明示拒絕，NEL paragraph，trailing spaces保留advance，control-only sourceOnlyRanges無ordinal。
- W4：candidate final-line先resolve fallback再量測，preliminary paragraph coverage不是拒絕依據，所有attempts同budget，coverage/overflow優先次序明示。
- W5：pinned emoji sequence classes、tag/keycap/unqualified拒絕，one-glyph加bounded semantic-component counterfactual proof，VS用cmap證據；不宣稱驗字型圖像文化語意。
- W6：glyph-local stroke→fill/final visual order，round join/butt cap/miter固定，bounds/AA/working表示明示，identity用M2同backend容差。

新fixtures未跑；只是規劃修補。CLI validate通過不代表塑形/描邊已驗。
