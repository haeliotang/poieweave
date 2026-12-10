# ICCR Phase 7 Report — Scale Gradient and Virtual Ecosystem

Baseline `5ed20f80`.

Added `bench.rs`:

- deterministic chain generator `ore -> r1 -> ... -> rN`;
- `measure_scale` records nodes, recipes, elapsed ms, producible resources and
  blocked recipes;
- sweep at 16/64/256/1024 nodes; evidence in `scale.json`;
- closure reaches the chain tail at all scales with zero blocked recipes.

Added `ecosystem.rs`:

- `EcosystemSpec { nodes, seed, ore, energy, energy_per_step, recycle, wear,
  sustain_loop }`;
- layers: energy, ore, tooling, part chain, optional recycling and net-zero
  maintenance loop;
- deterministic seeded jitter;
- `Trajectory { Stable, Degenerate, Collapse, Recovering }` classification
  using cycle certificates, invariants, capability degradation and recovery.

Tests: 3 scale + 4 ecosystem. All pass.

## Honest scope

`Stable` means a repeated-state certificate under the fixed deterministic
policy and finite model. It is not a physical or economic sustainability claim.
Scale points are diagnostics and do not replace correctness tests.
