# Poieweave P69 — step 级能量/物料联合规划

基线 `6da0b36f`。

- 新增 `energy_material_plan`；
- 每 step 同时计算 electric-energy 需求（J）与非能量物料变化；
- `JointPlan` 返回 final_materials、energy_required_j、per-step energy；
- 物料不足 fail-closed；
- 2 个库测试覆盖 base-08 replace-sleeve-p1。

## 边界

energy_required_j 来自 process input 声明，尚未与 engine 的 interval energy ledger 对账；
不是能量/物料联合优化器。
