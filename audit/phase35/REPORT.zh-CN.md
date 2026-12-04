# Poieweave P35 — 递归生产、自修复与净产能

基线 `1be34fc4`。

## 模型

- 机器具备 capability 与 health；
- `produce` 消耗能量、产出零件并造成磨损；
- `repair` 消耗零件与能量，恢复 health；
- `build` 消耗零件与能量，新增机器能力，实现再生产/扩张；
- 三条策略：noop（只生产）、repair（优先维修）、expand（维修 + 扩张）。

## 预注册结果

```text
64 seeds
UNRESOLVED = 0
expand capacity mean delta = +1.312（从 1.0 起）
```

每个 seed 检查：

```text
parts_conservation
energy_conservation
negative_inventory
machine_accounting
negative_capacity
health_range
build_repair_cost
energy_cost
```

## 负例

6/6 mutants 被 invariant checker 检出：

```text
free_build
duplicate_machine
negative_parts
energy_creation
free_repair
health_overunity
```

## 边界

这是**会计级**模型：证明在该模型内“零件/能量守恒 + 维修成本 + 建造消耗”
下可以实现净产能扩张，不证明物理可行性、制造工艺、供应链或工业安全。
