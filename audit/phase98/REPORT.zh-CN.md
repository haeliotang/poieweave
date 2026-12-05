# Poieweave P98 — 三轮多目标累计

基线 `8bc19e53`。

n98：

- 3 轮，每轮候选 slow 10000s/1 J、fast 1000s/2 J；
- 权重 duration=1，每轮选择 fast；
- 累计 process energy = 6 J；
- electric-energy 100 → 94；
- 每轮 round.from_checkpoint_hash 链接上一轮 checkpoint。
