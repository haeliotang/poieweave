# Poieweave P88 — 无 explicit group 的 energy residual

基线 `9ea32796`。

新增 n88：base-08、无 services、无 explicit group、load=0：

```text
model initial electric-energy = 144000000 J
final                          = 324000000 J
generated_j                    = 360000000 J
first trace inventory_before   = 324000000 J
residual                       = -180000000 J
```

观察：

- residual 与 explicit group 无关，是 engine 通用路径问题；
- first trace inventory 已等于 final，说明首段之后 inventory 未再增长；
- ledger 的 generated 比 inventory 实际增加多 180 MJ。

结论：

```text
generic_energy_inventory_ledger_divergence   OBSERVED
energy_ledger_reconciliation                 NOT ESTABLISHED
```

n88 固定这些数值；若 engine 能量路径修复，测试会失败并提示更新。
