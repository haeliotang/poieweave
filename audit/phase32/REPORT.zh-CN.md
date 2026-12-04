# S5-V N32 — Canonical Parameterized DAG

基线 `80b21230`。

- Rust canonical scheduler 新增 task-level predecessors；
- unknown/cyclic dependency 在调度前拒绝；
- chain/fork/join 由 predecessor start-time 约束；
- v24 历史 41 证书冻结，v25 41 successors 签发，v24/v25 verifier + tamper 通过；
- 无动态任务图、重规划或自主恢复声明。
