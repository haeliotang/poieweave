# Poieweave P94 — 能耗最优动态轮次

基线 `dbf4fc95`。

n94 流程：

1. 构造两个候选 group：process 能耗 2 J / 1 J；
2. `joint_optimize::choose` 选择 1 J 候选（index 1）；
3. 用该候选生成 authorization；
4. `run_dynamic_round` 执行 attempt 1；
5. 验证：

```text
process_j = 1.0
electric-energy 100 -> 99
round.from_checkpoint_hash == cp.state_hash
```

## 边界

仅单轮选择；未证明全局最优、多目标最优或跨轮累计最优。
