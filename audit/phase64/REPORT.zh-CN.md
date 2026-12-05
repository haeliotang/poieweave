# Poieweave P64 — explicit group 物料流规划

基线 `70ec9a23`。

- 新增 `material_plan` 模块；
- 按 task/step 顺序应用 process inputs/outputs；
- 明确排除 `electric-energy`，能量仍由 engine energy ledger 管理；
- 物料不足、未知 process fail-closed；
- 3 个库测试覆盖 replace-sleeve-p1 的 sleeve/grease/worn-sleeve 流。

## 边界

尚未接入 canonical engine 的计划/commit 路径；当前是独立规划器，不改变执行语义。
