# ICCR Model Specification v1

Status: versioned model spec for `poie-iccr` at report schema
`poie.iccr-report/1`. It describes the implemented, scoped model; it is not a
physical-industry standard.

## 1. Production hypergraph JSON

```json
{
  "resources": ["ore", "steel"],
  "equipment_types": {
    "press": {
      "id": "press",
      "capabilities": ["stamp"],
      "initial_health": 1.0,
      "min_health": 0.2,
      "wear_per_use": 0.0
    }
  },
  "equipment": [
    {"id": "bootstrap", "kind": "press", "health": 1.0, "verified": true}
  ],
  "recipes": [
    {
      "id": "make-steel",
      "inputs": [{"resource": "ore", "amount": 1.0}],
      "outputs": [{"resource": "steel", "amount": 1.0}],
      "outputs_equipment": [],
      "requires_capabilities": ["stamp"],
      "requires_equipment": [],
      "duration_s": 1.0,
      "energy_j": 0.0,
      "waste": [],
      "verified": true
    }
  ],
  "initial_inventory": {"ore": 8.0}
}
```

Rules:

- quantities are non-negative; exact executable search accepts integer
  quantities only and rejects fractional input in that domain;
- `outputs_equipment` entries create equipment instances; they are unverified
  unless `verified_on_completion = true`;
- capability sets come only from verified equipment whose health is at least
  `min_health`;
- cycles without bootstrap resources never enter the structural least fixed
  point;
- validation rejects duplicate recipe ids, unknown resources/types, negative
  quantities and invalid health.

## 2. Report schema

`iccr-report/1` fields:

```text
schema, spec_version, graph_fnv1a64,
closure {capabilities, producible_resources, producible_equipment, blocked},
bootstrap [BootstrapSolution],
bootstrap_search_limit,
executable_witnesses [ExecutableWitness],
executable_search_limit,
reproduction {cycles, final_state},
sustainability {cycles_run, cycle_certificate, invariants_hold,
                inventory_exhausted, capability_degraded,
                max_depth_without_repeat}
```

The certificate hashes the exact case-file bytes with FNV-1a 64 so an external
checker can recompute it independently:

```bash
cargo run -q -p poie-iccr --bin iccr-certificate -- experiments/iccr/gate3-case.json > report.json
python3 scripts/verify-iccr-report.py experiments/iccr/gate3-case.json report.json
```

## 3. Exactness and search boundaries

| result | meaning |
| --- | --- |
| structural closure | least fixed point; over-approximation of executability |
| minimal bootstraps | exhaustive over supplied candidate bundles; all inclusion-minimal solutions |
| executable witness | bounded exact integer BFS witness; `SearchLimit` is not infeasibility |
| finite-horizon repeat | sufficient certificate under fixed policy; not an infinite-horizon decision |
| net expansion | component accounting; equipment counts are never capability |

## 4. Known limitations (v1)

- no timed/exclusive capacity scheduling in the exact BFS;
- equipment manufacturing not inside the integer BFS;
- canonical bridge is adapter-level; the canonical explicit-group scheduler does
  not enforce ICCR capability requirements (recorded negative result);
- no stochastic failure model, no transport layer, no repair-policy synthesis;
- no physical calibration, no safety certification.

## 5. Compatibility

`spec_version = iccr-model/1` changes require a successor certificate and an
impact analysis; historical certificates are frozen and never rewritten.
