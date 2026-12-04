# N28 Revalidation

Reproduced defects:

1. `s0-0` has `parallel=true`, `tools=true`, both tasks assigned exclusive
   `tool-t1`, overlapping 9000–19800, and N28 classified it `ACCEPTED`.
2. N28 expected came from the N26 time oracle; resource exclusivity was not
   part of the legality computation.
3. `survived_s` was not in the C/fmpy strict comparison.
4. `audit/phase28/check_certificate.py` only checked SHA-256.
5. The 22-case matrix was copied from N26 and not re-executed in N28 CI.

Witness: `canonical/resource-false-pass.json`. Frozen hashes:
`manifests/n28-freeze.json`.
