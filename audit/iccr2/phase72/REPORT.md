# ICCR-II Phase 72 Report — Scale Exactness and Gap

Baseline `7c4ee9fe`.

- Added scale diagnostic test for chain graphs of 16, 64 and 256 nodes: each is
  resolved as exact optimal within budget 50,000; greedy and exact costs both
  equal the node count with absolute gap 0; any SearchLimit is reported as
  unresolved rather than gap 0.
- Exactness on arbitrary 16–256 DAGs and on 1024 nodes remains NOT ESTABLISHED.
- No engine change; v55 remains chain head.
