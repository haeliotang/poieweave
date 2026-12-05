# Poieweave P99 — 10 轮多目标稳定性

基线 `881248b1`。

n99：10 轮，每轮 slow 10000s/1 J 与 fast 1000s/2 J，权重 duration=1：

- 10 轮全部选择 fast；
- 累计 process energy = 20 J；
- electric-energy 100 → 80；
- 每轮 attempt 1..10 与 lineage 链一致。
