# Poieweave P96 — 加权多目标方案选择

基线 `9820b302`。

- 新增 `multi_objective`；
- 目标：energy_j、duration_s、material_used；
- `choose(model, candidates, initial, weights)` 返回最小加权分候选；
- 负权重拒绝；
- 3 个库测试：能量权重、时间权重翻转、负权重拒绝。

## 边界

加权标量化选择，不是 Pareto/全局最优；未接入动态轮次执行。
