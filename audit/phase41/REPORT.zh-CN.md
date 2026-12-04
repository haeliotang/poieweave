# Poieweave P41 — 有界多尝试授权

基线 `780f13e1`。

- 新增 `FileAttemptLedger`：每个 execution 最多 N 个 attempt，每个 attempt 使用独立
  authorization id；
- attempt 文件原子 `create_new`，commit 文件 fsync + rename；
- crash 在 attempt claim 与 commit 之间时，下一次 attempt 可用剩余预算；
- 预算耗尽返回 `attempt budget exhausted`，已 commit 返回 `already committed`；
- 新增 2 个集成测试覆盖 crash 后重试与预算耗尽。

## 边界

允许的是**同一 checkpoint/plan 的有界重试**，不是动态新任务图；每次 attempt 仍需
独立签名授权。canonical 语义未变，v28 冻结、v29 签发。
