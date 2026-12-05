# Poieweave P78 — 跨站点审计链比对

基线 `6c3c2d6e`。

- 新增 `chain_compare`；
- 两侧先独立 `audit_chain_verify::verify`；
- 逐 attempt 比较 authorization 与 checkpoint hash；
- 长度不一致报告 Diverged 与缺失轮次；
- final bundle state hash 也参与比较；
- 3 个库测试。

## 边界

只做检测，不做自动修复或共识；不一致时 fail-closed 由上层决定。
