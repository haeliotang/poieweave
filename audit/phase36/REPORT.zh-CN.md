# S5-V P36 — Runtime Step-Level Resource Release

基线 `47674a3e`。

- `TaskStepObservation` 记录每个 step 的 process/resources/start/end；
- `TaskResourceObservation.steps` 保存完整 step 序列；
- TaskRelease 时按 **尚未结束的 step** 计算 needed resources，已结束 step 的资源从
  `execution_dependencies` 中释放并进入 `released_resources`；
- checkpoint 的 `active_dependencies` 可观察到 step 级释放；
- 新增集成测试：多步任务第二步失败时，第一步资源已释放，第二步资源仍 active；
- v26 冻结，v27 41 successors 签发。
