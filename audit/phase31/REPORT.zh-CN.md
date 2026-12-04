# S5-V N31 — Compositional Task-Graph

基线 `17d6fca7`。

```text
N30 verifier strictness + replay portability + no-shell   VERIFIED
federation fixed-port race                                VERIFIED (20/20)
parameterized DAG reference model                         PARTIAL
resource lifecycle / properties / 64 held-out             PARTIAL
canonical/FMI DAG extension                               NOT ESTABLISHED
certificate / CI                                          NOT ESTABLISHED
```

DAG 参考模型支持串行、并行、分叉、汇合、多级依赖、循环拒绝、robot/tool
独占、库存消耗；64 个预注册图中 property checker 报告 0 失败。该模型目前
不是 canonical/FMI 的第二实现，因此不构成跨实现一致性结论。
