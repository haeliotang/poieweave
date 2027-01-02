# Networks of many sites: worlds, plans, bounds

Contract for `crates/poie-evolution/src/{network,scale,campaign,trial,index}.rs`
and the independent `audit/iccr3/reference/network_ref.py`. The rules of the
world are those of `../MODEL-SPEC.md`; nothing was added to them.

## 1. Worlds

`network(topology, n, seed)` is a world of n sites. A **node is a site** with
its own machines, lorries, stocks, reserves, energy and authorizations, not a
machine and not a variable.

- **Goods and processes.** Four raw materials, fourteen intermediates and
  parts, three products (pump, controller, robot) and repair kits: 22 goods,
  24 processes that make them, among them two ways to make gears and two to
  make cases. Shared machines: seven kinds serve all processes. Larger worlds
  have f families of goods, f the least number with 256 f^2 >= n; the robot of
  one family needs the controller of the next, so families do not separate.
- **Sites.** Each knows about three processes (every process is known equally
  often, give or take one), has one machine of every kind these need, a solar
  field, one lorry for every two roads out, two kits, and reserves that
  refill. Half of the sites may have a customer, for one product.
- **Roads** take 1 to 4 ticks. Ten topologies: chain, ring, star, tree, grid,
  random, small-world, scale-free, layered, clusters. In the irregular ones
  (random, small-world, scale-free) one road in twenty, drawn for each pair,
  goes one way only.
- **Stranded sites.** One site in 64 can send and not receive; customers there
  can only be served with what the site makes itself. In a chain and a ring it
  is the last site only, in a tree only leaves.
- **Wear.** Machines last 120 batches and lorries 1,000 journeys between
  repairs, lose a tenth of that for good at every repair, and age. A repair
  takes a kit, which the network has to make. No machine can be built: these
  worlds do not last for ever and no claim is made that they do.

**Demands** of a campaign: about one site in eight (all that may, at 16
sites) wants 1 to 6 pieces of its product, drawn from the seed.

**Shocks** at ticks 40, 160, 320 and 640: ceil(n/64) machines destroyed, as
many broken, as many roads closed for 60 ticks, one site short of energy.
Planner and sites see what has happened, never what is scheduled.

## 2. Closure

`first(g, v)`: the earliest tick at which good g can be at site v if every
machine and lorry were free and every reserve full. It is the least fixed
point of: 0 if in stock; `first(g, u) + delay` over roads (u, v); the latest
input's `first` plus the duration over recipes at v. Computed by Knuth's
generalisation of Dijkstra's algorithm. By induction along any schedule no
good is anywhere sooner. A demand with `first` infinite is **impossible**.

At the end of a campaign a demand not met is called impossible only if it
stays so with every closed road open and every broken machine that can be
repaired working. Everything else not met is **unresolved**.

## 3. Lower bound on the time of a campaign

Let T be when the last customer that can be served is served.

**Critical path.** T >= P = max over demands of first + 1 (using a piece takes
a tick).

**Prices.** Give every limit i (a machine, the lorries of a site in
piece-ticks, its energy, a reserve) a price p_i >= 0. Let w(g, v) be the least
cost of a piece of g at v: a batch costs its machine ticks, energy and
reserves at these prices plus its inputs, divided by its pieces; a journey
costs its ticks and energy per piece. Let limit i offer a_i at once and r_i
per tick, and let it be of no use in s_i of the T ticks. Then

    sum_d pieces_d w(d)  <=  sum_i p_i (a_i + r_i (T - s_i)).

*Proof.* Attribute every piece of work in the schedule to the delivered pieces
it served, by shares. By the definition of w, what is attributed to a piece
delivered at v costs at least w; work that served nobody costs at least
nothing. So the left side is at most the price of all useful work. Useful work
at limit i is at most a_i + r_i (T - s_i). ∎

For a machine s_i = min(P, h_i + e_i): h_i the least `first` of a complete set
of inputs over its recipes, e_i the least time from any of its products being
there to some customer having used it. No useful work lies in the first h_i or
the last e_i ticks; if h_i + e_i > T there is none at all, and min with P <= T
keeps the inequality true. The same for lorries, over the goods they may
carry. For energy and reserves s_i = 0. A lorry carries at most 20 pieces, so
it offers 20 piece-ticks per tick. Solved for T:

    T >= ( sum_d pieces_d w(d) - sum_i p_i a_i + sum_i p_i r_i s_i ) / sum_i p_i r_i.

All numbers are integers and w is rounded down, which only lowers the bound.
The prices are the **proof**: `network_ref.py` computes `first`, w, e and s
itself from the specification and the prices. Any non-negative prices give a
true bound; good ones come from the multiplicative weights method for maximum
concurrent flow (the more crowded a limit, the dearer).

The **gap** is T of the executed campaign divided by the bound. It is an upper
bound on how far from optimal the schedule is, not the distance itself.

## 4. Plans

A plan says how many batches of what each site makes and how many pieces each
road carries, no times. It is laid out a few pieces at a time: each goes the
way on which it is expected to be finished first, where a machine or lorry is
expected to be busy for 1.5 times the work already laid on it. It is looked
for among the 1,024 sites nearest to the customer, four times as many if that
fails, and so on.

**Limit.** A plan may settle about 120 million states (a good at a site), at
most a quarter of them for prices. If that is not enough, more pieces are
planned at once and fewer rounds set prices; the plan is then marked
**search-limited** (`SEARCH_LIMIT`). The limit is on states, not on seconds,
so that results do not depend on the machine.

**Carrying out.** Every site starts, at every event that concerns it, what its
part of the plan asks for and its stock allows, furthest behind first, and
sends lorries where most is waiting. *A plan cannot block itself:* totals
balance (tested), goods only depend on earlier goods, and round trips of one
good can only hold up themselves.

On a shock all plans are dropped and a new one is made from what is there,
running batches and journeys included. So is one when everything stands still
and something is missing; if roads are closed, time passes until one opens.
After twelve plans the campaign ends with what is missing unresolved.

## 5. A trial

1. Generate and load; closure; plan; carry out (**quiet campaign**, scored
   against the bound).
2. The same world with shocks: several campaigns one after another, restocking
   kits (**long run**). Half way a checkpoint is written, the world dropped,
   and another resumed from the file goes on.
3. Replay of the whole journal; recovery from the journal cut off in the
   middle of an entry after two thirds, and carrying on from there.

Each stage is timed by itself, memory is the peak of the whole process.

## 6. What changed in the kernel

The rules did not. Questions a world asks itself all the time (who holds this
machine, what stands here, what happens next) are answered from an index
instead of by looking through everything; the index is derived, never stored
or hashed, and `invariants::audit` builds it anew and compares. A journey no
longer copies the world. `DurableWorld` no longer copies the world for every
command: many can be written and synced together, here at the end of an
instant once 64 KB have come together, and if that fails the world takes no
more commands. `submit` still syncs every single one. All earlier
rounds reproduce byte for byte.
