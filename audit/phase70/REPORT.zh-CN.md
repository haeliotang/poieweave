# Poieweave P70 — joint plan 能量对账（负结果）

基线 `de348a81`。

尝试将 `energy_material_plan` 的 process 能量需求与 engine final inventory 的
electric-energy 变化对账。

## 观察

使用 base-08 `replace-sleeve-p1`，options load_kw=0，无故障/补给：

```text
initial inventory electric-energy = 144000000 J
engine final electric-energy      = 324000000 J
joint plan energy_required_j      = 1800000 J
```

## 结论

engine 期间存在 generation/curtailment 等 energy ledger 项，使 inventory 净值
不等于 process 能量需求；因此：

```text
engine_energy_ledger_reconciliation   NOT ESTABLISHED
joint plan energy = process input 需求，不是 engine net inventory delta
```

本轮未修改 engine 语义，未把 reconciliation 计入已建立能力；v32 证书保持有效。
