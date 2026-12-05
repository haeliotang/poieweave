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

## 勘误（P87 后续审计）

进一步检查发现 trace 的第一条 `inventory_before` 已经是**第一个 energy interval 之后**的值
（144 MJ + 27 MJ 首段发电 = 171 MJ），不是 engine 的初始库存。因此：

- engine 初始库存仍应为 model `initial_inventory` = 144 MJ；
- 正确 residual 仍为 **-153 MJ**（不是 P87 中的 -180 MJ）；
- 未记录项仍为 153 MJ。

n86 已恢复为以 model initial 对账，并固定 residual = -153000000 J；同时保留对
trace first `inventory_before` = 171000000 J 的观察，用于说明该值不是初始库存。
