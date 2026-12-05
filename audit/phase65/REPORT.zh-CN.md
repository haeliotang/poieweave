# Poieweave P65 — canonical 物料 commit

基线 `ca320f75`。

- `start_explicit_repair` 调用 material planner；
- 非能量物料变化写入最后一个 plan 的 remaining_inventory；
- `apply_plans` 在 group commit 时统一校验/应用；
- electric-energy 仍由 energy ledger 管理，不双计；
- 集成测试：base-08 replace-sleeve-p1 完成后产生 worn-sleeve-p1；
- v29 冻结，v30 41 successors 签发。

## 边界

物料变化在 group commit 应用，不是 step 完成时；动态任务图/material 组合尚未验证。
