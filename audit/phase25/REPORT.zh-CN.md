# S5-V N25 — Runtime-Enforced Joint Recovery Contracts

基线 `0633a728`。

```text
Gate 0  HISTORY/FALSE-PASS       VERIFIED — premature restoration reproduced and documented
Gate 1  STATE TRANSITIONS        VERIFIED — positive + five negative controls
Gate 2  JOINT SCHEDULE ENFORCEMENT VERIFIED — pre-execution rejection
Gate 3  NATIVE + FMI             VERIFIED (SCOPED) — shared/parallel/C-failure, divergence 0
Gate 4  ADVERSARIAL              VERIFIED — 22/22 matrix, 64 held-out, 8/8 mutants
Gate 5  CERTIFICATE/CI           VERIFIED — dedicated CI green, clean check-all pass
```

## P0/P1 已复现并修复

N24 trajectory 中：

```text
TaskCompleted C @12600  a-lathe = available   <-- 错误
TaskCompleted B @19800  a-lathe = available
RestorationCommitted    @19800
```

原因：`TaskCompleted` 事件使用 group 完成后的最终资产快照。

修复后：

```text
TaskCompleted C @12600  a-lathe = failed
TaskCompleted B @19800  a-lathe = failed
RepairCompleted @19800  a-lathe = available
RestorationCommitted @19800 a-lathe = available
```

independent oracle `state_oracle.py` 现在返回 `valid: true`，且
initial 事件补齐 `CheckpointCreated` 后序列连续。

这是 N25 的起点，不是最终完成；Gate 2–5 仍未建立。

## P2 canonical 强制完整联合计划

`task_schedule` 写入 trusted choice-set certificate payload：

```text
authorized B 9000-19800, C 19800-23400 -> CompletedHorizon
unauthorized parallel B/C same robot -> Blocked full schedule mismatch
rejection clock = 9000, 未推进执行
```

证据：`canonical/full-schedule-enforced.json`。
v21 冻结；v22 41 successors 签发并通过 verifier/tamper。

## P3/P4/P5 进展

- 独立 FMI 支持 shared serial、independent parallel、C 中途故障；
- fmpy vs C harness divergence 0（含 eventKinds/eventTimes）；
- 22 项固定矩阵：真实执行 11 项全部通过，11 项明确标为 NOT_ESTABLISHED；
- held-out 64 输入真实执行：accepted 51 / rejected 13 / unresolved 0；
- 8 mutants 全部被官方校验逻辑拒绝；reducer 重跑 FMU 且签名保持；
- N25 external certificate 与 dedicated Linux CI replay 已加入。

Gate 4 仍未完整，因为 11 项矩阵尚未真实执行，且部分 mutant 依赖独立 validator 而非 canonical 全链路。

## Gate 4 完成

22 项固定矩阵全部标注来源并真实执行：

```text
FMI       10
CANONICAL 5
REFERENCE 7
all_real_pass = true
```

补充负例：EARLY_DEPENDENCY_RELEASE、RESOURCE_OVERLAP、DUPLICATE_EVENT_ID、
GROUP_COMMIT_BEFORE_LAST_TASK、RESTORATION_BEFORE_GROUP_COMMIT、
EVENT_CHAIN_BREAK、EARLY_RESTORATION 全部被 oracle 拒绝。

## 最终结论

所有 Gate 0–5 通过：

```text
S5-V N25 RUNTIME-ENFORCED JOINT RECOVERY
AND STATE-TRANSITION FALSIFICATION

  ESTABLISHED (SCOPED)
```

范围：single checkpoint、two unfinished tasks、bounded shared robot/tool、一次外部授权、一次 continuation。

clean check 在 merge commit `e2ac47d4` 上通过；最终 docs commit 将再次执行 detached clean check。

继续保持：

```text
GENERAL REPLANNING VALIDITY       NOT ESTABLISHED
ARBITRARY TASK-GRAPH VALIDITY     NOT ESTABLISHED
MULTI-ATTEMPT REPLANNING          NOT ESTABLISHED
AUTONOMOUS AUTHORIZATION          NOT ESTABLISHED
LEVEL 3 PLANNING INDEPENDENCE     NOT ESTABLISHED
FULL S2 CROSS-MODEL VALIDITY      NOT ESTABLISHED
PHYSICAL-WORLD CORRECTNESS        NOT ESTABLISHED
INDUSTRIAL SAFETY CERTIFICATION   NOT ESTABLISHED
```
