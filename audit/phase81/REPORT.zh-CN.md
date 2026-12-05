# Poieweave P81 — 单 active-site 切换协议

基线 `55e1463b`。

- 新增 `switch_protocol`；
- `active-site.json` 记录 active、epoch、lease token/generation；
- `activate` 必须持有当前 lease，epoch 递增；
- `is_active` 同时校验 lease token/generation；
- 旧 lease generation 无法写 marker；
- 无 marker 即无 active site；
- 3 个库测试。
