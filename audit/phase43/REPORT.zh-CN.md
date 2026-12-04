# Poieweave P43 — 动态任务图授权绑定

基线 `891f9341`。

- 新增 `DynamicGraph` 与 `DynamicGraphAuthorization`；
- 每个动态图授权绑定 `state_hash` 与 `graph_hash`；
- controller 原子消费授权（`create_new`），同一授权重放失败；
- 新 state 必须使用新授权才能执行；
- 动态图通过容量感知 scheduler 执行；
- 新增 4 个库测试。

## 边界

这是动态任务图授权协议模块，不是 canonical checkpoint resume 的新图执行；
canonical 新图仍需要在 engine 内部开放，并将触发 v30 successors。
