# Poieweave P60 — checkpoint + round 跨文件事务

基线 `a8fd3cd4`。

- 新增 `round_bundle`；
- stage 目录包含完整 checkpoint 快照 + round 记录；
- intent 文件标记 stage ready；
- commit 原子 rename stage -> bundle；
- crash 在 intent 后：recover 校验文件完整后 promote；
- crash 在 intent 前：load fail-closed；
- 新增 3 个库测试。

## 边界

未验证真实掉电后 fsync 持久性；recover 需要人工/启动时触发；未与 writer lease 组合
成单一原子提交协议。
