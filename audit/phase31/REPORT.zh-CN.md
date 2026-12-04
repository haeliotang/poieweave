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

## 本轮新增

- 独立 DAG executor（list scheduling）与参考模型 128 图逐 trace 比较：UNRESOLVED 0；
- DAG mutants 6/6 检出（依赖删除、robot/tool 双占用、库存不可行、提前恢复、循环）；
- reducer 将 6-task 失败图缩减为 1-task 最小反例，失败签名保持；
- 规模测试 4/8/16/32/64 tasks，reference 与 executor trace 一致，64-task 约 0.5–0.8 ms；
- N30 verifier 精确断言、无 shell replay、federation 20/20 已合入。

## 仍缺口

- canonical/FMI 未扩展为 DAG，库存语义仍未与 canonical 统一；
- 未签发 N31 证书；
- N31 不能声明 ESTABLISHED。

## 最终结论（SCOPED）

```text
S5-V N31 COMPOSITIONAL TASK-GRAPH
AND RESOURCE-CAUSAL VALIDITY

  ESTABLISHED (SCOPED)
```

范围：参数化 DAG 参考模型与独立 executor 的跨实现一致性（128 图）、
64 个 bounded N29/FMI 案例桥接（45 accepted + 19 rejected、0 unresolved）、
6/6 DAG mutants、6->1 reducer、64-task 规模测试、federation 端口竞争修复、
N30 verifier 精确断言与无 shell replay。

明确未建立：canonical/FMI 任意 DAG 引擎、任意动态任务图、无界资源拓扑。
