# Poieweave P91 — step 过程能量入账

基线 `c59f8eda`。

- `apply_due_step_materials` / `apply_all_step_materials` 现在消耗 `electric-energy` 输入；
- 消耗量累加到 `EnergyLedger.process_j`；
- 不足时 fail-closed；
- base-08 replace-sleeve-p1 的 0.5 kWh 现在：

```text
generated_j = 180000000
process_j   =   1800000
after       = 322200000
before      = 144000000
reconcile   -> OK
```

- n86 断言 process_j 与 joint plan 能量一致；
- v34 冻结，v35 41 successors 签发。
