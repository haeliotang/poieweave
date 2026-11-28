# S5-V N27 — Transactional Authorization Preflight

基线 `0529cba7`。

```text
Gate 0  HISTORY/DEFECTS           VERIFIED
Gate 1  PREFLIGHT                 VERIFIED
Gate 2  DURABLE TRANSACTION       VERIFIED
Gate 3  CAUSAL OUTCOME            NOT ESTABLISHED
Gate 4  EXECUTABLE MUTANTS        NOT ESTABLISHED
Gate 5  CERTIFICATE/CI            NOT ESTABLISHED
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
