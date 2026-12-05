# Poieweave P85 — energy 分解模型与跨主机阻塞登记

基线 `234622f7`。

- 新增 `energy_decomposition`；
- `EnergyLedger { generated, load, curtailed, process }`；
- `net_j = generated - load - curtailed - process`；
- `reconcile(before, after, ledger, tolerance)` 返回 residual；
- 负分量拒绝；
- 3 个库测试。

## BLOCKED

`cross-host real partition` 需要第二台主机或容器网络，本地无法建立真实跨主机网络分区；
登记为 BLOCKED (environment)，不虚构跨主机结果。现有 localhost socket 分区实验保持
SCOPED，不升级为真实网络分区。
