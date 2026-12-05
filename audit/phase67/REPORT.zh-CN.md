# Poieweave P67 — 动态图物料流缺口审计（负结果）

基线 `4732e222`。

- 尝试在 dynamic graph resume 路径验证 step-time material flow；
- 观察到 dynamic subgroup 执行完成后 checkpoint inventory 仍保留输入物料、未产生输出；
- 已将其固定为 `#[ignore]` 的 known-gap 回归测试，避免误报为已修复；
- 结论：`dynamic graph material flow` 保持 NOT ESTABLISHED。

## 下一步

定位 dynamic resume 的 step end 时间基准与 `apply_due_step_materials` 触发条件；修复后取消 ignore 并签发 v32 successors。

## 根因定位

调试确认：

- dynamic group 确实进入 `start_explicit_repair`；
- 但 dynamic resume 走的是 **fast commit path**，不进入 `run_engine_inner` 的 clock 循环；
- `apply_due_step_materials` 只在 clock 循环中调用，因此 resume/dynamic 路径从未应用 step material。

修复方向：在 resume fast commit 之前显式应用已完成的 step material，或在 resume 中引入统一的 step completion 处理；该变更将触发 v32 successors。
