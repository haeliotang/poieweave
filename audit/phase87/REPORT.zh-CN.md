# Poieweave P87 — energy ledger residual 根因审计

基线 `d4da713e`。

修正 n86 的初始值来源：使用 engine trace 的第一条 `inventory_before`，而不是
model 的 `initial_inventory`。

观察：

```text
model initial electric-energy   = 144000000 J
engine trace initial            = 171000000 J   (+27000000 J 差异)
generated_j                     = 333000000 J
engine final                    = 324000000 J
residual (engine initial -> final - generated) = -180000000 J
```

结论：

- engine 实际初始 inventory 与 model `initial_inventory` 不一致（+27 MJ）；
- 即使使用 engine 初始值，仍有 -180 MJ 未记录消耗/容量项；
- `engine_energy_ledger_reconciliation` 保持 NOT ESTABLISHED。

n86 现在固定：

```text
engine_before == 171000000
model_before  == 144000000
generated_j   == 333000000
residual      == -180000000
```

未来修复会使测试失败并提示更新证据。
