# Poieweave P63 — localhost TCP 两站点 lease 分区测试

基线 `3e7f9797`。

- 两站点各自监听 loopback TCP；
- prepare/commit 通过真实 socket；
- 第二站点分区时 prepare 失败，整体 fail-closed；
- takeover 后旧 generation 无法 commit；
- 3/3 结果通过。

## 边界

仍是 localhost、单机、受控分区；不声明真实网络分区、跨主机时钟偏差或共识。
