# S5-V N34 — Canonical Multi-Step Plans

基线 `b3cb6cf0`。

- `ExplicitRepairTask.steps: Vec<ExplicitTaskStep>` 支持一个 task 内有序多 process step；
- scheduler 每个 step 独立占用资源，plan 内顺序执行；
- task-level predecessor 指向 predecessor 的最后一个 step；
- legacy 空 steps 行为不变；
- 新增 scheduler multistep 测试与 engine 集成测试；
- v25 冻结，v26 41 successors 签发。
