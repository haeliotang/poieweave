# Poieweave P56 — 动态轮次授权/attempt/lineage 绑定

基线 `040400ff`。

- 新增 `dynamic_attempts` 模块；
- 每轮先校验 dynamic auth 的 checkpoint+graph 绑定；
- 再占用 attempt slot（FileAttemptLedger）；
- 通过 canonical dynamic executor 执行；
- 成功后生成 lineage checkpoint 与 round 记录；
- 集成测试覆盖 attempt1/2、预算耗尽、旧授权跨 checkpoint 拒绝。

## 边界

lineage 仍为内存 checkpoint 链；attempt ledger 与 lineage 持久化尚未原子联合。
