# Poieweave P51 — SIGKILL checkpoint 崩溃审计

基线 `c84a963c`。

- 新增 crash writer bin；
- 子进程完成原子 save 后被 SIGKILL：重启 load 成功且 state hash 一致；
- 子进程只写 tmp、未 rename 时被 SIGKILL：load fail-closed；
- 新增 2 个集成测试。

## 边界

这是进程级 SIGKILL，不是硬件掉电/文件系统断电；未做并发 writer 审计。
