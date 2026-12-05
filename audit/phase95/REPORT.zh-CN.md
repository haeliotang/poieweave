# Poieweave P95 — 跨轮能耗累计与稀缺切换

基线 `a61cc378`。

n95：

- cheap 候选：1 J + 消耗 1 rare；
- expensive 候选：3 J，不消耗 rare；
- 初始 rare=1；
- 第 1 轮选 cheap（能耗 1 J，rare→0）；
- 第 2 轮 cheap 不可行，选 expensive（3 J）；
- 累计 process energy = 4 J；
- 两轮 attempt 1/2 与 lineage 链保持一致。
