# Poieweave P42 — 两站点授权复制模型

基线 `906d2466`。

- 新增 `distributed` 模块：两站点 prepare/commit；
- 第一站点 prepare 后第二站点不可用 -> abort 第一站点，不进入执行；
- 两站点 commit 成功后再次 reserve 返回 AlreadyCommitted；
- 第二站点 commit 失败返回 `Uncertain`，且第一站点已 COMMITTED、第二站点仍 PREPARED；
- 这是研究级文件协议，不是 Raft/Paxos，也不声明网络分区下的线性一致性。

新增 3 个库测试。
