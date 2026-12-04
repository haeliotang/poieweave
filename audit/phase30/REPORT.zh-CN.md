# S5-V N30 — Evidence Closure

基线 `31ba4161`。

```text
Replay execution + fail-closed        VERIFIED (7/7 commands exit 0, evidence unchanged)
Mutants rebuilt from fixed source     VERIFIED (6 FMU + 2 canonical)
Canonical resource-conflict tests     VERIFIED (3 native tests)
Federation flaky tracking             VERIFIED (attempt 1 failure + attempt 2 rerun)
Certificate / CI                      PARTIAL
```

## Federation flaky 根因

attempt 1：两个本地进程竞争同一固定 loopback port，site-b `Address already in use`，
site-a 收到重复 sequence，最终 summary 为空、diff 失败。attempt 2 rerun 成功。
证据：`flaky/federation-flaky.json`。

## N30 完成情况

```text
replay: 7/7 commands exit 0, evidence unchanged, fail_closed=true
mutants: 6 FMU rebuilt from current model.c/xml/build script + 2 canonical, 8/8 detected
canonical resource tests: 3/3
flaky: attempt 1 failure + attempt 2 rerun + root cause retained
N30 certificate: 8 semantic tamper negatives rejected
```
