# Poieweave P100 — 多目标权重敏感性扫描

基线 `d99a9511`。

- 新增 `sensitivity`；
- `sweep(model, candidates, initial, energy_weights, duration_weights)`；
- 返回每格 `Point { energy_weight, duration_weight, chosen_index }`；
- 2 个库测试：网格同时出现两种选择、空网格为空。

## 边界

只是权重敏感性枚举，不是全局最优证明，也未接入动态轮次。
