# S5-V N26 — Independent Outcome Adjudication

基线 `234af0c7`。

```text
Gate 0  HISTORY/FIVE DEFECTS       VERIFIED
Gate 1  INDEPENDENT HELD-OUT       VERIFIED — 64 cases, 4 seeds, 0 unresolved
Gate 2  REAL MATRIX                VERIFIED — 22/22, real sources
Gate 3  PROTECTED RESUME           VERIFIED
Gate 4  EXECUTABLE MUTANTS/REDUCER VERIFIED — 4 executable + 8/8 negatives, real reducer
Gate 5  CERTIFICATE/CI             VERIFIED — dedicated CI + clean 4e2335d1
```

## P0 复核结论

N25 的 held-out expected 来自 actual FMU 输出；固定矩阵有 7 项硬编码
`True`；mutants 多数是改输出或直接设 flag；reducer 缩减的参数未进入模型；
N25 certificate limitations 与 CLAIMS/REPORT 口径冲突。

这些缺口已写入 `N25_ERRATA.json` 与 `N25_REVALIDATION.md`，N25 原始文件不改。
N26 将从独立期望、真实 held-out、受保护 resume 和 executable mutants 重新建立验收。

## 完成情况

```text
held-out: 64 cases / 4 seeds
ACCEPTED 48 / REJECTED 16 / UNRESOLVED 0

fixed matrix: 22/22
FMI 13 / CANONICAL 4 / REFERENCE 5

protected resume: full schedule required; missing/legacy/downgrade rejected before clock advance
executable mutants: 4 (build hashes + outputs + oracle decisions)
all negatives: 8/8 detected
reducer: task C duration 3600 -> 1800 (real FMU input), signature preserved
v22 frozen; v23 41 successors issued
```

## 最终结论

```text
S5-V N26 INDEPENDENT OUTCOME ADJUDICATION
AND FAIL-CLOSED RECOVERY EVIDENCE

  ESTABLISHED (SCOPED)
```

clean check 在 merge commit `4e2335d1` 上通过；最终 docs commit 将再次执行 detached clean check。

继续保持：

```text
GENERAL REPLANNING VALIDITY      NOT ESTABLISHED
ARBITRARY TASK-GRAPH VALIDITY    NOT ESTABLISHED
MULTI-ATTEMPT REPLANNING         NOT ESTABLISHED
AUTONOMOUS AUTHORIZATION         NOT ESTABLISHED
LEVEL 3 PLANNING INDEPENDENCE    NOT ESTABLISHED
FULL S2 CROSS-MODEL VALIDITY     NOT ESTABLISHED
PHYSICAL-WORLD CORRECTNESS       NOT ESTABLISHED
INDUSTRIAL SAFETY CERTIFICATION  NOT ESTABLISHED
```
