# Poieweave P90 — energy ledger tail 双计修复

基线 `dae31ccb`。

根因：tail 段先把新 flow 加入 `interval_flow`，随后又把 `take(interval_flow)` 的累计值
整体加入 `energy_ledger`，导致 loop 已累计的发电被重复计入。

修复：

- tail 的 `Ok(flow)` 直接累加 `energy_ledger`；
- 删除 `take(interval_flow)` 之后的二次累加。

结果：

```text
1h: before 144M, after 153M, generated 9M  -> reconcile OK
20h no-group: after 324M, generated 180M   -> reconcile OK
explicit group: after 324M, generated 180M -> reconcile OK
```

n86/n88/n89 已从“固定 residual”改为“reconcile 成功”断言。

v33 冻结，v34 41 successors 签发。
