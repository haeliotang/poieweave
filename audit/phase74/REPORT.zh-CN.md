# Poieweave P74 — lease 绑定 exactly-once 门

基线 `b06c061c`。

- 新增 `lease_gate`；
- claim/complete 都必须持有当前 writer lease；
- gate owner = lease token + generation；
- lease 过期接管后旧 owner 被 fencing，无法 complete；
- 3 个库测试。

## 边界

仍是单机文件协议；未与网络租约或跨站点共识结合。
