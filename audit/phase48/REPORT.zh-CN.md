# Poieweave P48 — 持久化动态 lineage

基线 `bcf09769`。

- 新增 `dynamic_persist` 模块：JSONL append + fsync；
- reload 时验证 round 顺序与 predecessor 链；
- malformed 行、断链、重复 round 均 fail-closed；
- 新增 3 个库测试。

## 边界

持久化只记录 lineage 元数据（round/from/to/group/survived_s），不包含完整
checkpoint 状态；未验证跨进程崩溃恢复与并发写。
