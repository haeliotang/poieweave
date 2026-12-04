# Poieweave P45 — 独立 step 级库存账本

基线 `1af9a23e`。

- 新增 `step_ledger` 模块，按 task step 顺序应用 process inputs/outputs；
- 每步记录 consumed / produced / inventory_after；
- 输入不足、未知 process 均 fail-closed；
- 新增 3 个库测试。

## 边界

这是独立账本，不是 canonical 运行时 step 级库存；尚未把 ledger 接入 engine 的
inventory 状态机与 checkpoint。
