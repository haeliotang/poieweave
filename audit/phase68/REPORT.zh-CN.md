# Poieweave P68 — dynamic resume step material 修复

基线 `0b4200ca`。

- 根因：resume fast commit 不经过 clock 循环，step material 从不触发；
- 修复：在 resume commit 前调用 `apply_all_step_materials`，仅 explicit group；
- 原 known-gap ignored 测试改为 active，并验证：
  - sleeve-x 被消耗；
  - worn-x 被产生；
- v31 冻结，v32 41 successors 签发。
