# Poieweave P76 — 端到端审计链

基线 `461697af`。

新增集成测试：

```text
n76_end_to_end_audit_chain_lease_gate_round_journal_bundle
```

按顺序串联：

1. writer lease acquire；
2. lease-bound gate claim；
3. dynamic round 执行（attempt 1）；
4. gate complete；
5. round journal append；
6. checkpoint/round bundle commit；
7. 校验 journal/bundle/gate/checkpoint 哈希一致；
8. 负例：同一 authorization 再次 claim 被拒绝；tampered journal lineage verify 失败。

## 边界

本地单进程、文件持久化；未做分布式或多主机审计链。
