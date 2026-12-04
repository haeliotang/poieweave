# Poieweave P44 — 控制器级动态 resume 授权

基线 `076cd35d`。

- 新增 `dynamic_resume` 模块；
- `DynamicResumeAuthorization` 绑定 checkpoint `state_hash` 与 `group_hash`；
- 新任务图可以从 checkpoint 时间开始被调度；
- 已完成任务不允许在新图中重放；
- 错误 checkpoint / 错误图 / 错误签名被拒绝；
- 新增 3 个库测试。

## 边界

这是 controller-level 调度，不是 canonical event loop 内执行新图；未产生
canonical checkpoint/event/asset 状态提交，因此不声明 canonical dynamic resume。
