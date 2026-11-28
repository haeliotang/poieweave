# N27 Revalidation

Frozen N27 evidence is preserved. Four gaps are recorded:

1. All causal rows mark `selected_robot`, `tool_occupancy`,
   `dependency_closure`, `inventory_state` as `NOT_OBSERVED`.
2. `unexplained_critical_divergence` is hard-coded to 0.
3. `CAUSAL_OUTCOME_CONTRACT.md` still says Gate 3 is not established while
   N27 CLAIMS marks it VERIFIED.
4. The certificate replay list contains non-executable entries such as
   `python3 audit/phase27/reducer/result.json`.

Machine-readable errata: `N27_ERRATA.json`; frozen hashes:
`manifests/n27-freeze.json`.
