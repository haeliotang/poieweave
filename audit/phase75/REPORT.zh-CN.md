# Poieweave P75 — localhost TCP 两站点 lease-bound gate

基线 `c6f77b5b`。

- 两站点 TCP 协议增加 gate_claim/gate_complete；
- gate 记录 owner = token#generation；
- 两站点都必须接受 claim/complete；
- 某站点分区时跨站点 claim 失败；
- takeover 后旧 generation 无法 complete；
- 3/3 通过。

## 边界

仍是 localhost、单机、受控分区；不声明真实网络分区或共识。
