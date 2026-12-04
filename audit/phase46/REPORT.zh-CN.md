# Poieweave P46 — Canonical 动态任务图执行

基线 `9a12951f`。

- 新增 `dynamic_engine::resume_dynamic_graph`；
- 动态授权绑定**原始 checkpoint state hash + 新图 hash**；
- 在本地 checkpoint 副本中扩展新 task ids，构造 choice-set certificate；
- 通过 canonical `resume_engine_with_authorization` 执行新任务图，产生 canonical
  events / asset restore / inventory outcome；
- 集成测试：checkpoint 后新增 task C（依赖 B），与已有 B 一起完成，返回
  `CompletedHorizon`；
- 错误 graph 授权的动态执行被拒绝；
- 已完成任务重放被拒绝。

## 边界

动态扩展只存在于本次调用的 checkpoint 副本；没有持久化多轮 dynamic
checkpoint lineage，也没有新的 graph-attempt ledger。v29 证书链继续有效。
