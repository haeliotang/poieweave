# N25 Revalidation

Five concrete gaps were re-read from the frozen N25 files:

1. **Held-out expected came from actual execution.**
   `audit/phase25/held-out/run_heldout.py` computes
   `accepted = o["completed"] == 1 or o["preStartInvalidated"] == 1`,
   i.e. the FMU output defines the expectation.
2. **Fixed matrix contains hard-coded PASS.**
   `run_matrix.py` calls `add(..., True, ...)` for N24-06/08/09/11/17/19/20.
3. **Mutants are mostly output edits or flags.**
   M1/M4/M6 mutate output JSON after the FMU run; M2/M7/M8 directly set detected.
4. **Reducer does not change model inputs.**
   The removed failures/candidates/waits are never passed to the FMU; only
   `cf`/`par` are used, so the rerun is identical.
5. **Certificate/REPORT/CLAIMS disagree.**
   The N25 certificate limitations still say Gate 4 partial (11 cases) and final
   clean pending, while N25 CLAIMS marks all gates VERIFIED and the REPORT says
   ESTABLISHED.

Frozen hashes: `manifests/n25-freeze.json`. Machine-readable errata:
`N25_ERRATA.json`. N25 files are not modified.
