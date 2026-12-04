# Poieweave P38 — Multi-Holder Capacity Failure

基线 `902e8dc0`。

- 新集成测试：robot-m1 capacity=2，两个任务同时持有；
- failure at 12000s 触发 `repair interrupted`；
- checkpoint 记录 applied failure `robot-m1`，未完成持有任务仍在 `unfinished_tasks`；
- 观察到中断时已有 holder 完成的情况，因此**不**声明“所有 holder 必然同时失效”；
- 无引擎语义变更，v28 继续有效。
