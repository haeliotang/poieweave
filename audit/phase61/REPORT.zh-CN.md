# Poieweave P61 — lease + bundle 提交协议

基线 `ac8b5794`。

- 新增 `lease_bundle`；
- commit 必须持有当前 lease；
- 在 lease 下 stage + commit bundle，并写 checkpoint；
- recover 只允许当前 lease owner；
- stale owner 无法恢复已 stage 的 attempt；
- 新增 3 个库测试。

## 边界

仍为本地文件协议；未做掉电持久性证明，也未做跨站点 lease。
