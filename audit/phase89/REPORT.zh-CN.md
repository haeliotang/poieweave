# Poieweave P89 — 1 小时能量隔离实验

基线 `e029c655`。

n89：base-08、无 services、horizon=3600s、load=0：

```text
initial electric-energy = 144000000 J
final                   = 153000000 J   (+9000000 J)
ledger generated_j      =  18000000 J   (2x inventory increase)
first trace inventory   = 153000000 J
```

结论：

- 1 小时内 ledger generated 正好是 inventory 实际增量的 2 倍；
- first trace 已等于 final，说明后续 interval 的库存更新没有进入最终 outcome；
- 这是 engine 能量路径的通用缺陷，不是 explicit group 或 repair 特有。

```text
one_hour_energy_ledger_double_count   OBSERVED
energy_ledger_reconciliation          NOT ESTABLISHED
```
