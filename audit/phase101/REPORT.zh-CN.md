# Poieweave P101 — 动态轮次权重敏感性

基线 `a9d144c4`。

n101：同一模型/初始状态，3 轮 dynamic rounds，两组权重：

```text
duration=1 -> 每轮选 fast (2 J)，累计 6 J
energy=1   -> 每轮选 slow (1 J)，累计 3 J
```

两种设置下 lineage/attempt 均保持，累计成本随权重变化。

## 边界

单场景权重对照，不是全局最优或多目标 Pareto 证明。
