# N30 Revalidation

Closed in N31 P0:

1. N30 verifier used `startswith('VERIFIED')`; replaced by exact claims/inputs/limitations/replay comparison against `expected-n30.json` plus certificate SHA pin.
2. Replay now runs argv lists with `shell=False`; shell metacharacters, absolute script paths and missing files fail closed.
3. Federation parent held ephemeral ports only inside a closure and released before spawning, racing children; now the parent holds listeners until both children spawn and children retry binding.
