# S5-V P37 — Canonical Shared Capacity Execution

基线 `245f9e95`。

- `AssetDoc`/`Asset` 新增 `capacity`（默认 1）；
- `start_explicit_repair` 在任一资源 capacity>1 时使用 `schedule_tasks_with_capacity`；
- 新增集成测试：两个任务同时占用 capacity=2 的 robot-m2，TaskCompleted 时间相同；
- 默认 capacity=1 路径保持旧行为；
- v27 冻结，v28 41 successors 签发。
