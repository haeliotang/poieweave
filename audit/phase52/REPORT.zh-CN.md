# Poieweave P52 — 并发 checkpoint writer 审计

基线 `222a2c66`。

- writer 支持 at_s 参数；
- 两个 writer 并发写同一目录：最终 checkpoint 为其中一个完整版本（at_s 100 或 200），state hash 有效；
- 写入后 reader 连续 100 次 load，未出现部分文件；
- 新增 2 个集成测试。

## 边界

观察到 last-writer-wins；没有锁或协调保证，也未验证不同 state hash 的并发覆盖是否可接受。
