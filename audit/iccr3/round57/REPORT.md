# ICCR-III Round 57 — Networks of 16 to 16,384 Sites (Gate 11)

**Verdict: PASS**, S1 to S6. Of the hypotheses H1 is **false**, the other four
hold. Registered in `PREREG.md` (commit `550b3dab`) before any registered
network was generated; reproduce with `audit/iccr3/reference/round57.sh DIR`
(about 20 minutes on eight threads). Terms, plans and the bound:
`DEFINITIONS.md`.

182 networks of ten topologies went through a whole life: load, closure, plan,
a quiet campaign, several campaigns with machines destroyed and roads closed,
a stop and a resumption half way, a full replay and a recovery from a torn
journal. The Python kernel re-executed all 12.2 million journal entries and
agrees with every event; the judge derived every closure, bound and delivery
itself and agrees with every number.

## Size

Ranges are over the networks of a size. A node is a site.

| Sites | Networks | Assets | Processes | Goods | Dependency edges | Batches at once | Journeys at once | Entries in the long run |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 16 | 50 | 70–96 | 36 | 22 | 719–1,582 | 11–19 | 12–22 | 4,449–16,661 |
| 64 | 50 | 278–403 | 36 | 22 | 2,995–7,131 | 14–41 | 15–54 | 8,013–19,807 |
| 256 | 50 | 1,137–1,648 | 36 | 22 | 12,109–30,867 | 58–129 | 73–200 | 25,338–79,320 |
| 1,024 | 20 | 4,574–6,641 | 62 | 43 | 91,255–244,550 | 228–402 | 346–722 | 53,243–205,931 |
| 4,096 | 10 | 18,387–26,750 | 114 | 85 | 0.7–2.0 million | 738–1,567 | 412–2,840 | 65,962–491,342 |
| 16,384 | 2 | 89,570–91,440 | 218 | 169 | 10.7–10.9 million | 4,951–5,184 | 7,939–11,697 | 609,783–1,028,309 |

Processes include using up each product and repairing each kind of machine.
A dependency edge joins a good at a site to one it is needed for there, or to
the same good at the other end of a road.

## Service

| Sites | Wanted, quiet | Met | Impossible | Unresolved | Wanted, long run | Met | Impossible | Unresolved | Plans | Shocks met |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| 16 | 1,490 | 1,490 | 0 | 0 | 17,498 | 16,022 | 875 | **601** | 907 | 200 |
| 64 | 1,362 | 1,316 | 46 | 0 | 17,900 | 17,393 | 507 | 0 | 819 | 200 |
| 256 | 5,540 | 5,387 | 153 | 0 | 69,710 | 67,986 | 1,724 | 0 | 825 | 200 |
| 1,024 | 9,342 | 9,095 | 247 | 0 | 53,534 | 52,239 | 1,295 | 0 | 217 | 76 |
| 4,096 | 18,179 | 17,729 | 450 | 0 | 35,832 | 34,873 | 959 | 0 | 55 | 28 |
| 16,384 | 14,629 | 14,175 | 454 | 0 | 29,058 | 28,157 | 901 | 0 | 10 | 6 |

Nothing undelivered is known to have been possible (for the 601 see below).
Impossible are
customers at sites nobody can send to and, at 16 sites, products whose only
makers were destroyed.

## H1 was wrong

I expected nothing to be unresolved. In four networks of 16 sites (chain,
ring, star, random, all seed 5701) the long run leaves 601 pieces unresolved.
At that size every process has only two places. The shocks destroyed the last
machine that could melt glass; one piece of glass was left and a batch of
chips takes two. Chips, boards, controllers and robots were finished for good.
The registered closure asks whether a good can be *had*, not how *much*, so it
could not say so, and the trial reported the demands as unresolved.

**After scoring** I had `after57.py` count: a recipe that needs more of a good
nobody can make than the whole network still holds is struck out, until
nothing changes. All 601 pieces are then proven impossible
(`results/after.json`). That was done knowing the result and changes neither
the score nor the verdict on H1. The registered closure is too weak for small
networks that lose their last machine of a kind.

## Distance from the best possible

Time of the quiet campaign divided by the lower bound no schedule can beat.
The true distance from the optimum is at most this.

| | 16 | 64 | 256 | 1,024 | 4,096 | 16,384 |
| --- | --- | --- | --- | --- | --- | --- |
| median gap | 1.57 | 1.67 | 1.78 | 1.86 | 1.89 | 2.04 |
| worst gap | 2.41 | 2.32 | 2.34 | 2.24 | 3.36 | 2.23 |
| best gap | 1.22 | 1.12 | 1.26 | 1.25 | 1.46 | 1.84 |
| time against a crowd-blind plan, median | 0.80 | 0.68 | 0.40 | 0.23 | – | – |
| crowd-blind was faster in | 5 of 50 | 2 of 50 | 5 of 50 | 3 of 20 | – | – |

- **The gap grows slowly with size**, from 1.6 to about 2.
- **Only at 16 sites do the prices matter**: there they give the bound in 49 of
  50 networks. From 64 sites on capacity is ample and the critical path is the
  bound everywhere. The gap then measures what queues and lorry changes cost
  on the way, and the bound says nothing about crowding.
- **The worst, 3.36, is the star of 4,096 sites**: everything passes one hub.
  Its busiest limit alone needs 72 ticks where the bound says 47, so part of
  that gap belongs to the plan. I did not trace the rest.
- **Seeing queues matters more the larger the network.** From 64 sites on a
  crowd-blind plan was faster only on chains and rings, where nearly
  everything shares one way and detours to idle machines do not pay.

## Limits that were met

Both plans at 16,384 sites were search-limited, in the quiet campaign: fewer
rounds set prices (about ten of 24 before a quarter of the 120 million states
was spent), while pieces were still laid out two at a time. No other plan met
the limit. Nothing was given up, nothing crashed.

## Time and memory

Medians in seconds on an Apple M1 Pro with 16 GB while up to seven trials and
other programs ran; one thread each. Not reproducible to the digit;
`measured/` has every network.

| | 16 | 64 | 256 | 1,024 | 4,096 | 16,384 |
| --- | --- | --- | --- | --- | --- | --- |
| generate and load | 0.002 | 0.002 | 0.006 | 0.025 | 0.12 | 0.41 |
| closure | 0.000 | 0.000 | 0.001 | 0.010 | 0.18 | 1.5 |
| plan, with bound | 0.002 | 0.007 | 0.08 | 2.2 | 13 | 57 |
| carry out, journalled | 0.04 | 0.04 | 0.17 | 0.80 | 3.3 | 9.6 |
| replan, all in the long run | 0.003 | 0.012 | 0.27 | 4.5 | 15 | 60 |
| long run | 0.58 | 0.62 | 4.4 | 20 | 40 | 159 |
| checkpoint | 0.005 | 0.005 | 0.015 | 0.05 | 0.22 | 1.3 |
| resume | 0.001 | 0.002 | 0.008 | 0.06 | 0.25 | 0.54 |
| replay of the long run | 0.13 | 0.31 | 1.1 | 2.1 | 5.2 | 15 |
| recovery from a torn journal | 0.11 | 0.24 | 0.88 | 1.7 | 3.7 | 10 |
| peak memory, MB (largest) | 39 | 49 | 177 | 505 | 1,099 | 2,907 |
| states of a good at a site | 352 | 1,408 | 5,632 | 44,032 | 348,160 | 2,768,896 |
| states settled by a plan | 14,303 | 54,075 | 440,566 | 6.7 million | 29 million | 114 million |
| commands carried out per second | 22,000 | 26,000 | 22,000 | 21,000 | 27,000 | 40,000 |
| pieces delivered per tick | 0.2 | 0.3 | 1.0 | 3.9 | 12 | 41 |

Peak memory is that of replaying, which holds the journal; checkpoints avoid
it in use.

**Against the kernel before this round.** The same journal (random topology,
seed 1) replayed by the kernel of `47f193ec` and by this one, same final
state, processor seconds: 16 sites 0.011 and 0.006; 64 sites 0.059 and 0.012;
256 sites 0.61 and 0.035; 1,024 sites 13.0 and 0.18. It grew with the square
of the size and no longer does.

## Checks

- Eleven earlier rounds were reproduced byte for byte with the indexed kernel;
  CI repeats all of them on the final code.
- All eight tampered pieces of evidence were refused: a later bound, prices
  that do not prove it, a negative price, an extra delivery, a delivery called
  impossible, an earlier finish, a missing entry, cargo nobody made.
- 57 tests, eight of them new.

## Gate 11

Every criterion has evidence for these networks: six sizes, ten topologies
(two at 16,384 sites), all quantities reported, every stage apart, 1,024 sites
end to end with nothing unresolved, and the limits at 16,384 named. The
registered condition is met and the gate becomes PASS **within this scope**:
generated networks, one author, one computer, one process per network.

Not shown: that any real network looks like these; optimal schedules; more
than one machine of a kind at a site; building machines at scale (these
networks wear out in the end); many computers sharing one world; planning
while the world goes on, since plans here take no time in it.
