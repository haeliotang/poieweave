# S5-V N33 — Canonical DAG Scheduler Conformance

基线 `b9b7eadf`。

- 新增 `poie-s5v-n33-dag-schedule`：JSON 图 → canonical `schedule_tasks`；
- 独立 Python oracle 重实现相同优先级规则；
- 128 个随机 DAG（3–10 tasks，2–4 resources）逐 start/end/makespan 比较：0 unresolved；
- 6/6 负例（漏 predecessor、忽略资源、反优先级、双占用、错误 duration、接受环）；
- 128-task scale：makespan 与独立 oracle 一致；
- 未改变 canonical 语义，v25 证书继续有效。
