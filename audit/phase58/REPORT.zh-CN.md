# Poieweave P58 — 两阶段 round 事务

基线 `f17889b4`。

- 新增 `round_transaction`；
- `begin` 写 pending 记录（tmp+rename+fsync）；
- `commit` 原子 rename 为 committed；
- load 遇到 pending 直接 fail-closed；
- committed 记录校验 attempt 顺序与 lineage 链；
- 新增 3 个库测试。

## 边界

attempt slot 本身仍由 FileAttemptLedger 单独占用；本阶段只实现 round 记录的两阶段提交，
不等于 attempt + journal 的单一原子事务。
