# Poieweave P66 — step-timed 物料流

基线 `d8f81867`。

- RunningRepair 记录 applied_steps；
- 每个 step 结束时立即应用非能量物料 flows；
- 中断 checkpoint 反映已完成 step 的物料变化；
- 移除 P65 的 group commit 物料 delta，避免双计；
- 新增集成测试：两步任务第一步完成后中断，checkpoint 含 worn-sleeve；
- v30 冻结，v31 41 successors 签发。
