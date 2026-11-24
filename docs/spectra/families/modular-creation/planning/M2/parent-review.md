# M2 parent review

三份全文已讀。全部保留M1node-v1與planned前置，無family amendment。

- A採用：Picture IR保留隔離界線，working premultiplied color到最終輸出才resolve，不能重複gamma/tone-map。拒絕A把cutout-matte runtime加進首批：M2未取得vision-analysis reference，本案只shape-mask；透明已處理素材仍可作一般image/video。
- B採用：explicit affine避開Geometry::of的contain/整數置中/clamp；source map與media時間映射分開；root invocation/bindings不能僅用definitionDigest快取。既有preview會容忍部分decode失敗，M2 exact不能沿用silent omission。
- C採用：實際PNG preview與bounded PNG sequence+manifest，不以返回plan冒充可渲染；permission在cache/accessor/delivery都檢查；cancelled-but-running保留permit/pins。
- 主審選擇：M2提供standalone frame-grid context，不寫Project、不宣稱timeline export入口已支援modules；exact輸出完整成功才公開manifest。第一個色彩profile明示SDR sRGB輸出、linear/premultiplied working surface，不默默處理未核可HDR profile。
- 來源核對：gpu.rs有premultiplied working storage/straight output resolve；motion-blur package length單位px、angle為deg，可作唯一初期vetted spatial effect。不是快門blur，不允許任意shader/effect id。
- MCP/registry演進使用新增entry/version，不改M1已發布schemas；primitive新增型別須經generic registry承接而非creation-modules語意漂移。
