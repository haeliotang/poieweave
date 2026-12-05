# Poieweave P83 — 恢复切换端到端演练

基线 `bbe51ad3`。

新增集成测试：

```text
n83_recovery_switch_drill_prefers_longer_chain_and_fences_old_site
```

流程：

1. 构造 site A（2 轮）与 site B（1 轮）；
2. `chain_compare` 检出分歧；
3. `recovery_apply` 选择 site A；
4. `switch_protocol::activate` 激活 A；
5. `active_gate` 在 A 上 claim/complete 成功；
6. B 的 claim 返回 NotActive；
7. 旧站点被立即 fencing。
