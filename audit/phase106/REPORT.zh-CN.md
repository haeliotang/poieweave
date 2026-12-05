# Poieweave P106 — joint plan 与 engine 执行一致性

基线 `679bcfec`。

n106：

- base-08，候选 replace-sleeve（0.5 kWh）与 turn-sleeve（2 kWh）；
- `joint_optimize` 选择 replace-sleeve（index 0）；
- 用该候选运行 canonical engine；
- 比对：

```text
out.energy_ledger.process_j == plan.energy_required_j
final_inventory 非能量物料 == plan.final_materials
```

两者一致，形成 planner 与 engine 的独立交叉验证。
