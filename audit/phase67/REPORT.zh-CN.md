# Poieweave P67 — 动态图物料流缺口审计（负结果）

基线 `4732e222`。

- 尝试在 dynamic graph resume 路径验证 step-time material flow；
- 观察到 dynamic subgroup 执行完成后 checkpoint inventory 仍保留输入物料、未产生输出；
- 已将其固定为 `#[ignore]` 的 known-gap 回归测试，避免误报为已修复；
- 结论：`dynamic graph material flow` 保持 NOT ESTABLISHED。

## 下一步

定位 dynamic resume 的 step end 时间基准与 `apply_due_step_materials` 触发条件；修复后取消 ignore 并签发 v32 successors。
