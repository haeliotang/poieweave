# ICCR-III Round 49 — Infrastructure, budgets and queues (Gate 1)

Registered before any scored run. Reproduce with
`audit/iccr3/reference/round49.sh DIR`; thresholds are encoded in `score49.py`.

Gate 1 lacked three things: infrastructure, resource budgets, and queues held by
the kernel. Their semantics are in MODEL-SPEC, "Site limits" and "Orders".

Development used seeds 980001–980600 and 981001–981060, which are not scored.
They exposed one fault, in the reference: a statement of the form
`waste += remove()` read the old waste before `remove` aborted other jobs and
added theirs. The kernel was right. They also showed that time never jumped past
the end of a budget period, because orders were nearly always waiting; a quarter
of the seeds now place none.

- **L1** 1000 random networks (seeds 1–1000, 150 commands each, refusals
  included) with random infrastructure, budgets, orders and withdrawals: kernel
  and reference agree throughout and no invariant is violated; at least 1000
  orders are served and 1000 withdrawn.
- **L2** `MUTANTS.txt` lists all 80 single-point changes of `limits_ref.py`
  (sha256 `9abcebdd4a5ec71f…`). No false alarm, and every survivor is one of these four:

| mutant | why no input can expose it |
|---|---|
| `meters:73:59:const` | default for a reserve the site lacks; only differences of the total are used |
| `depart:110:72:const` | value for a site without budgets, never read |
| `begin:90:8:drop` | an unknown site is refused by the lookup that follows |
| `execute:122:12:drop` | an unknown order is refused by the deletion that follows |

- **L3** 200 journals (seeds 2001–2200) of such worlds are cut at a random byte,
  recovered and sent again: all equal the uninterrupted run; all 200 with one
  altered digit are refused.
- **L4** Earlier rounds still reproduce byte for byte (CI jobs of rounds 44–48).

Unit tests in `tests/limits.rs` cover what a score does not show: exact limits,
who is aborted, fairness, independence of how time is divided, forged states.

Gate 1 will be claimed if L1–L4 hold, because each of its registered criteria
then has evidence. That claim concerns the successor kernel only.

## Not claimed

Kernel and reference share an author and a written specification. Orders name
their machines; assigning machines to orders remains planning. A provider under
repair or being scrapped keeps providing until the job ends.
