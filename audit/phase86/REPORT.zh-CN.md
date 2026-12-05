# Poieweave P86 — engine energy ledger 暴露（负对账结果）

基线 `531af68b`。

- `EngineOutcome` 新增 `energy_ledger`；
- run loop 累计 generated/load/curtailed；
- 集成测试 n86 在 base-08 explicit group 上观察：

```text
before electric-energy = 144000000 J
after                  = 324000000 J
generated_j            = 333000000 J
load/curtailed         = 0
residual               = -153000000 J
```

residual 不为零，说明 engine 的 inventory 变化与 ledger 的 generated/load/curtailed
分项仍不一致（存在容量/调度导致的未记录项）。

结论：

```text
engine_energy_ledger_exposure          VERIFIED (SCOPED)
engine_energy_ledger_reconciliation    NOT ESTABLISHED (residual recorded)
```

- v32 冻结，v33 41 successors 签发；
- 测试固定 residual，如果未来修复会失败并提示更新证据。
