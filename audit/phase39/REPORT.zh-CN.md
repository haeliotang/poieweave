# Poieweave P39 — 有界观测下的维护决策

基线 `368af12f`。

- 每个 seed 比较三种策略：noop、interval（±0.15 观测误差）、oracle（真实 health）；
- 64 seeds 全部满足 inventory/energy/health/cost 不变量，UNRESOLVED=0；
- interval 与 oracle 的净产能差距均值约 -0.09（本模型内噪声未造成系统性容量损失）；
- 4/4 状态 mutants 被会计不变量检出。

## 边界

这不是通用 POMDP，也不是 belief-space 规划；只验证有界观测误差下维修策略
仍满足守恒与成本约束。canonical 执行与动态任务图仍未建立。
