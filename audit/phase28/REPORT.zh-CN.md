# S5-V N28 — Native State Observability

基线 `8adbb1f3`。

```text
Gate 0  HISTORY/FOUR GAPS          VERIFIED
Gate 1  FMI OBSERVABILITY          VERIFIED
Gate 2  COMPLETE ORACLE            VERIFIED
Gate 3  HELD-OUT                   VERIFIED — 64 cases, 4 seeds, unresolved 0
Gate 4  EXECUTABLE MUTANTS         VERIFIED — 6 FMU + 2 canonical
Gate 5  CERTIFICATE/CI             VERIFIED — dedicated CI + clean 7f15d4f2
```

## P0 复核

N27 causal ledger 的 robot/tool/dependency/inventory 全部 `NOT_OBSERVED`；
`unexplained_critical_divergence` 被硬编码为 0；contract 与 CLAIMS 范围冲突；
certificate replay 含不可执行命令。详见 `N27_ERRATA.json`。

## N28 结果

- N28 FMU 原生输出 selected robot/tool、依赖释放时间、库存 checkpoint/afterB/afterC/restoration、failure id/time、占用区间、事件序列；
- C harness 与 fmpy 对 4 类场景逐字段比较 divergence 0；
- 64 held-out / 4 seeds：ACCEPTED 48 / REJECTED 16 / UNRESOLVED 0 / NOT_REPRESENTABLE 0；
- unexplained critical divergence 由比较动态计算 = 0；
- 6 个 FMU executable mutants + 2 canonical runtime negatives，8/8 检出；
- reducer 修改 task C duration 3600 -> 1800，重跑 FMU，签名保持；
- N27 hardcoded zero、NOT_OBSERVED、contract/claims 冲突、不可执行 replay 已记录在 errata。

## 最终结论

```text
S5-V N28 NATIVE STATE OBSERVABILITY
AND INDEPENDENT CAUSAL CONFORMANCE

  ESTABLISHED (SCOPED)
```

clean check 在 merge commit `7f15d4f2` 上通过；最终 docs commit 将再次执行 detached clean check。

继续保持：

```text
GENERAL REPLANNING VALIDITY       NOT ESTABLISHED
ARBITRARY TASK-GRAPH VALIDITY     NOT ESTABLISHED
MULTI-ATTEMPT REPLANNING          NOT ESTABLISHED
AUTONOMOUS AUTHORIZATION          NOT ESTABLISHED
LEVEL 3 PLANNING INDEPENDENCE     NOT ESTABLISHED
DISTRIBUTED EXACTLY-ONCE         NOT ESTABLISHED
FULL S2 CROSS-MODEL VALIDITY      NOT ESTABLISHED
PHYSICAL-WORLD CORRECTNESS        NOT ESTABLISHED
INDUSTRIAL SAFETY CERTIFICATION   NOT ESTABLISHED
```
