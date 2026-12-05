# Poieweave P97 — 多目标选择接入动态轮次

基线 `747fff7d`。

n97：

- 候选 slow（10000s，1 J）与 fast（1000s，2 J）；
- 权重 duration=1 选中 fast；
- 用 fast 生成 authorization 并执行 dynamic round；
- 验证 attempt=1、lineage from cp、process energy=2 J。

## 边界

仅单轮加权选择；未证明全局最优，也未做多轮多目标累计。
