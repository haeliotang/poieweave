# Poieweave P102 — 离散信念状态估计

基线 `c3485a67`。

- 新增 `belief`；
- `Belief { hypotheses, probabilities }`；
- `observe(prior, likelihoods)` Bayes 归一化；
- `entropy()`；
- `choose_observation(prior, candidates)` 选期望后验熵最低的观测；
- 3 个库测试。

## 边界

规划期离散模型；未接入 engine 的部分可观测执行，也未处理连续/相关不确定性。
