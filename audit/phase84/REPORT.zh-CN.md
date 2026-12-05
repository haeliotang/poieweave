# Poieweave P84 — localhost TCP 恢复演练

基线 `845fd166`。

- 两站点 TCP 服务记录 rounds/active/epoch；
- 比较链长度选择更长站点；
- 在两侧同时 activate 选定站点；
- 旧站点 gate_claim 立即返回 not_active；
- 分区时 activate 失败；
- 3/3 通过。
