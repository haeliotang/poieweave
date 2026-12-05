# Poieweave P59 — 单一原子 attempt+journal 记录

基线 `bfc51c5c`。

- 新增 `round_commit` 模块；
- 每个 attempt 对应一个 `<attempt>.round.commit` 文件；
- 文件创建即消费 attempt（create_new）；
- 记录同时包含 attempt、authorization、graph、from/to、survived_s；
- torn/partial 记录 load fail-closed，且 attempt 已被消费；
- 校验 attempt 顺序与 lineage 链；
- 新增 4 个库测试。

## 边界

这是单文件原子记录，不是文件系统事务；未验证掉电后 fsync 的实际持久性，
也未与 checkpoint 写入组成跨文件事务。
