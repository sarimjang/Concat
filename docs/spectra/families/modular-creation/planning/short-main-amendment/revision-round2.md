# Wide-time repair round 2 — final recheck pending

前輪3C已被critic判定解決，剩W1/W2本輪修正：

- W1：design的v2 Clip/source_time_at與舊floor/import段落加local historical標籤並直接指v3；legacy-only排除retained features；task1.4 historical evaluator vectors與task1.6 v3 vectors分開；wide envelope公式明示只限module-main-contained-v1。
- W2：source detail改closed mappingKind affine/curve union。Affine offset/reference保持Time128，不製造F64 c；incoming uncertainty仍傳播而非全部假稱singleton。Curve保留F64 offset/outward bounds、µs converted offset與唯一candidate。補non-decimal1/3 affine trace與inheritance fixtures。

兩輪substantive repair額度已使用；若仍有實質C/W則停下呈報，不自行第三輪。CLI validate通過不代替runtime驗收。
