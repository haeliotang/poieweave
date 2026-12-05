# Poieweave P93 — 最小能耗可行方案选择

基线 `7ff8714e`。

- 新增 `joint_optimize`；
- 对每个候选 group 调用 `energy_material_plan::plan`；
- 跳过不可行（物料不足/负库存）候选；
- 选择 `energy_required_j` 最小者；
- 同能耗保留最早候选；
- 3 个库测试（turn-sleeve vs replace-sleeve）。

## 边界

规划期选择，不是执行期优化；未考虑时间窗、并行资源或动态重规划。
