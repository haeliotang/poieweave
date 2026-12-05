# Poieweave P103 — 信念驱动的动态轮次选择

基线 `7bcd04d2`。

n103：

- uniform prior over available/failed；
- 观测 [0.95,0.05] → P(failed)<0.2；
- 观测 [0.05,0.95] → P(failed)>0.8；
- 高失败概率时选择 repair 候选；
- 通过 dynamic round 执行，attempt/lineage 保持。

## 边界

阈值规则，不是 POMDP 最优策略；观测模型为人工设定。
