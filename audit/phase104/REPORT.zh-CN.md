# Poieweave P104 — 观测强度敏感性

基线 `38a04a02`。

n104：

- prior [0.5,0.5]；
- observation strength 0.5..0.99；
- 后验 P(failed) 随 strength 单调；
- 首次超过 0.8 的强度为 0.9；
- zero evidence 仍拒绝。
