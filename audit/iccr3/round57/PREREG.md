# ICCR-III Round 57 — Networks of 16 to 16,384 Sites (Gate 11)

Registered before any registered network was generated. Reproduce with
`audit/iccr3/reference/round57.sh DIR`. Worlds, plans and the bound:
`DEFINITIONS.md`. Everything scored is deterministic; seconds and megabytes
are reported apart (`measured/`) and not compared.

## Question

How large an industrial network can the successor kernel carry through a whole
life (plan, carry out, lose machines, plan again, stop, resume, replay), how
near to the best possible are its schedules, and where does it have to give
up precision or give up altogether?

## Networks

| Sites | Topologies | Seeds | Campaigns in the long run |
| --- | --- | --- | --- |
| 16, 64, 256 | all 10 | 5701 to 5705 | 12 |
| 1,024 | all 10 | 5701, 5702 | 6 |
| 4,096 | all 10 | 5701 | 2 |
| 16,384 | grid, scale-free | 5701 | 2 |

182 networks. Each goes through the whole trial of `DEFINITIONS.md`, and every
one is judged by `network_ref.py`: closure and bound derived from the
specification, both journals re-executed event by event by the Python kernel,
deliveries counted from events, every shortfall classified again. Up to 1,024
sites the quiet campaign is also planned *crowd-blind* (queues ignored).

## What was already seen

The generator, planner and limits were developed on seeds 1 to 3 at all sizes
(tests use seeds up to 93 at 16 to 100 sites). The whole pipeline ran once on
seed 1: all topologies up to 1,024 sites, grid and scale-free at 4,096,
scale-free at 16,384. There S1 to S5 and all hypotheses held, with median gaps
of 1.66, 1.72, 1.79, 1.92, 1.99 and 2.37 from the smallest size to the
largest, so the hypotheses are expected to hold again, H2 at 1,024 sites by
the least margin. Crowd-blind plans were faster on some chains, rings and
none else. No network of seed 5701 or above was generated. An early version
called demands impossible that only waited for a closed road; it was corrected
before this registration.

## Scored: all must hold for PASS

- **S1** all 182 networks run to the end: no crash, no stop.
- **S2** judge and trial agree on everything in all of them: deliveries,
  times, bounds, closures, every event, hash chains, final states, and on what
  was met, impossible and unresolved in every campaign.
- **S3** no invariant is violated at the end of any campaign.
- **S4** the world resumed from a checkpoint, the one recovered from a torn
  journal and the one replayed from the start all end in the same state, and
  the torn one loses only the torn entry.
- **S5** all eight tampered pieces of evidence are refused and both untouched
  ones accepted.
- **S6** at least eight topologies at every size from 16 to 4,096, and all six
  sizes present.

## Hypotheses: reported either way, not needed for PASS

- **H1** nothing is unresolved up to 1,024 sites.
- **H2** up to 1,024 sites the median gap is at most 2 at every size and none
  exceeds 3.
- **H3** at 1,024 sites the plans take at most 0.8 of the time of crowd-blind
  ones, in the median.
- **H4** nothing is unresolved at 4,096 and 16,384 sites.
- **H5** the median gap is at most 3 at 4,096 and 16,384 sites each.

## What the result will be used for

If S1 to S6 hold and H1 holds at 1,024 sites, every criterion of Gate 11 has
been met for these networks and its status becomes PASS **with the scope
stated**: generated worlds, one author, one computer, one process. Otherwise
PARTIAL. No declared boundary changes: a bound within a factor is not optimal
planning, and a generated network is not an industry.

## Limits

One author wrote both implementations. Networks are generated from one family
of 24 processes; larger ones repeat it in variants. A site has at most one
machine of a kind. Gaps are measured against a lower bound that ignores the
order of work, so the true distance from the optimum is smaller by an unknown
amount. Machines cannot be built, so the long runs are long compared with a
campaign, not with the life of the network. Everything runs in one process:
scale here says nothing about many computers.
