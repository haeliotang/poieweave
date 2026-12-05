# Poieweave P57 — atomic attempt + lineage round journal

基线 `978bc007`。

- 新增 `round_journal` 模块；
- 每条记录包含 execution、attempt、authorization、graph hash、from/to checkpoint、survived_s；
- append + fsync；
- load 校验 attempt 连续且唯一、authorization 唯一、lineage 链连续；
- malformed / duplicate / broken line fail-closed；
- 新增 4 个库测试。

## 边界

journal 记录与 attempt claim 尚未在同一原子事务中提交；crash 可能留下 attempt 已占
但 journal 未写的状态，需要外部恢复策略。
