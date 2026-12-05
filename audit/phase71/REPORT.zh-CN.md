# Poieweave P71 — 三轮动态重规划闭环

基线 `e64f3ba5`。

新增集成测试：

```text
n71_three_round_dynamic_replanning_loop_persists_journal_and_bundles
```

流程：

- 从 fixtures checkpoint 出发；
- 连续 3 轮生成新任务图与 authorization；
- `run_dynamic_round` 占用 attempt 1/2/3 并执行；
- 每轮追加 round journal；
- 每轮 stage+commit checkpoint/round bundle；
- 验证 journal 链、bundle 链、最终 checkpoint hash 一致。

## 边界

仍为本地单进程、内存 checkpoint + 文件持久化；未测试分布式或多主机重规划。
