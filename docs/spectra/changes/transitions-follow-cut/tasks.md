## 1. 轉場依中心跟著剪點

- [ ] 1.1 先寫測試（應失敗）：concat-project 的 `a_transition_stays_centred_on_its_cut`，依 spec 的 Example concat-egy.18 四列：放慢 ×0.5、加速 ×2、ripple 刪除 4–8 s 的 clip（兩個轉場）。驗證：實作前前三列的斷言失敗。
- [ ] 1.2 實作 requirement「Linked lanes follow the main lane」的轉場規則：`follow_main` 的插入與刪除兩支，對 `ClipKind::Transition` 以中心點計算位移，`start` 下限 0；其他 clip 不變。驗證：1.1 通過，`cargo test -p concat-project` 全過。 [after: 1.1]

## 2. 收尾

- [ ] 2.1 主 spec clip-timing 的 Known Gaps 中 concat-egy.18 那一條改寫為剩下的情況（linkage 關閉、非主軌 ripple 時仍不跟；匯出仍靠 `cut_under`），Evidence 首尾行逐一確認。驗證：`spectra validate --specs` 通過。
- [ ] 2.2 workspace 測試全過。驗證：`cargo test --workspace` 0 failed，`spectra validate transitions-follow-cut`。 [after: 1.2]
