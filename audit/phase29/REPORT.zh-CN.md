# S5-V N29 — Resource-Causal Admissibility

基线 `7ffcd035`。

```text
Gate 0  HISTORY/FIVE GAPS          VERIFIED
Gate 1  RESOURCE ORACLE            VERIFIED
Gate 2  CANONICAL/FMI CONSISTENCY  VERIFIED
Gate 3  HELD-OUT/MUTANTS           VERIFIED
Gate 4  SEMANTIC VERIFIER          VERIFIED
Gate 5  CERTIFICATE/CI             PARTIAL
```

## P0 复现

N28 `s0-0`：`parallel=true`、`tools=true`，B/C 同时在 9000–19800 使用同一独占
tool-t1，却被分类为 `ACCEPTED`。这是资源因果 False PASS。详见
`canonical/resource-false-pass.json`。

## N29 结果

- 修复 N28 资源 false pass：`parallel=true + tools=true` 现在返回 `resourceRejected=1`、`rejected=1`，不执行任务；
- 独立资源 oracle：64 cases / 4 seeds，ACCEPTED 34 / REJECTED 30 / UNRESOLVED 0；
- C/fmpy 严格比较包含 resourceRejected、selected robot/tool、inventory、dependency release、survived_s；divergence 0；
- 22 项历史矩阵重新执行，22/22；
- 8/8 mutants 检出（6 FMU + 2 canonical）；reducer 真实修改 task C duration；
- 语义证书 verifier 检查 hash、version、predecessor、claims、limitations、evidence、replay；8 个 semantic tamper 全部拒绝。
