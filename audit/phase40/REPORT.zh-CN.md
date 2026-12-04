# Poieweave P40 — 状态驱动 DAG 重规划

基线 `da3fb6f5`。

- 每个 epoch 根据当前 failed machines、parts、energy 生成 DAG；
- DAG 中 `produce` 作为 `repair-*` 的前置任务；
- failure arrival 触发重新生成任务图；
- 64 seeds 预注册：
  - UNRESOLVED = 0；
  - 动态策略累计修复 440，静态单次规划 256；
  - 未出现负库存；
- 4/4 negative controls 检出。

## 边界

这是修复物流仿真，不是 canonical 动态任务图；授权仍是一次性，不支持多 attempt
replanning。P40 只证明状态驱动 DAG 生成在该模型内改善服务。
