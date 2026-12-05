# Poieweave P80 — 恢复决策执行路径

基线 `2313970e`。

新增 `recovery_apply`：

```text
apply(site_a, site_b, active, lease, initial_hash, record_dir)
  -> RecoveryRecord | NotOwner | Blocked
```

语义：

- 必须持有当前 writer lease；
- 决策为 Same -> 保持 active；
- UseSiteA/B -> 切换 active；
- BlockedFork -> 写入 blocked 记录并返回 Blocked，不切换；
- 两侧 chain 的 final hash 写入 recovery record；
- 不删除任何 evidence；
- 4 个库测试。
