# Poieweave P82 — active-site 绑定 gate

基线 `bdb3d881`。

- 新增 `active_gate`；
- claim/complete 前必须 `switch_protocol::is_active`；
- 非 active site 返回 NotActive；
- 切换后旧 site 立即被拒绝；
- 旧 lease 无法使用 active site；
- 3 个库测试。
