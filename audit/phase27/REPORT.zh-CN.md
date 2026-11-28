# S5-V N27 — Transactional Authorization Preflight

基线 `0529cba7`。

```text
Gate 0  HISTORY/DEFECTS           VERIFIED
Gate 1  PREFLIGHT                 VERIFIED
Gate 2  DURABLE TRANSACTION       VERIFIED
Gate 3  CAUSAL OUTCOME            VERIFIED (SCOPED) — 64 cases, unresolved 0
Gate 4  EXECUTABLE MUTANTS        VERIFIED — 6/6, executable 6
Gate 5  CERTIFICATE/CI            VERIFIED — dedicated CI + clean de7a6f87
```

## P0 复现

修复前：合法签名 + 非法 full schedule 的 durable resume 返回 Blocked，但
ledger 中已创建 `<auth>.claim`；preflight 还会消费 in-memory authorization
registry，导致合法执行被阻止。commit 未 fsync 文件/目录，且无 FAILED_CLOSED。

## P1/P2 修复

- 新增 `preflight_resume_authorization`，`consume_authorization=false`；
- durable wrapper 先 preflight，再 claim，再 execute，最后 commit；
- 预检拒绝不创建 claim、不推进时钟、不返回执行事件；
- ledger 增加 `FAILED_CLOSED`、文件+目录 fsync、原子 rename；
- commit 绑定 execution_id | checkpoint_hash | proposal_hash | survived_s；
- 8 进程并发 claim 恰好一个成功（沿用并通过的测试）。

## P3/P4

- 64 held-out（4 seeds）由独立 expected 裁决：ACCEPTED 48 / REJECTED 16 / UNRESOLVED 0；
- 比较 task start/end、completed、restored、event time monotonic、continuation failure time、survived_s；
- robot/tool/dependency/inventory 在当前 FMI 不可观测，显式记录为 NOT_OBSERVED；
- 6/6 negatives detected（6 executable）；reducer 真实修改 task C duration 并保持签名；
- C/fmpy divergence 0（沿用 N24/N26 严格比较）。

## 最终结论

```text
S5-V N27 TRANSACTIONAL AUTHORIZATION PREFLIGHT
AND CRASH-CONSISTENT RECOVERY

  ESTABLISHED (SCOPED)
```

clean check 在 merge commit `de7a6f87` 上通过；最终 docs commit 将再次执行 detached clean check。

继续保持：

```text
DISTRIBUTED EXACTLY-ONCE       NOT ESTABLISHED
GENERAL REPLANNING VALIDITY    NOT ESTABLISHED
MULTI-ATTEMPT REPLANNING       NOT ESTABLISHED
AUTONOMOUS AUTHORIZATION       NOT ESTABLISHED
LEVEL 3 PLANNING INDEPENDENCE  NOT ESTABLISHED
FULL S2 CROSS-MODEL VALIDITY   NOT ESTABLISHED
PHYSICAL-WORLD CORRECTNESS     NOT ESTABLISHED
INDUSTRIAL SAFETY CERTIFICATION NOT ESTABLISHED
```
