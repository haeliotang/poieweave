# Poieweave P55 — 两站点 lease 分区安全

基线 `5f4c52a0`。

- 新增 `site_lease` 模块；
- acquire 需要 primary + secondary 都成功，否则回滚 primary；
- commit 需要两站点都仍识别 token/generation；
- 过期后 takeover 递增 generation，旧 token 被 fencing；
- 新增 3 个库测试。

## 边界

这是本地目录模拟的两站点 lease，不是网络协议；不声明线性一致性、领导者选举或
时钟偏差容忍。
