# Poieweave P79 — 跨站点恢复决策

基线 `d0f6651c`。

新增 `chain_recovery`：

```text
decide(site_a, site_b, initial_hash)
  -> Same | UseSiteA | UseSiteB | BlockedFork { attempt }
```

规则：

- 两侧先独立验证；
- 同长度且内容一致 -> Same；
- 一方是另一方的严格前缀扩展 -> 选择更长链；
- 其它分歧 -> BlockedFork，不自动选择；
- 不修改任何 evidence。
