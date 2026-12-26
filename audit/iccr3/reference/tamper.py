#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Forge certificates and demand that both verifiers refuse them.

  tamper.py CASES_DIR KERNEL_BINARY

A certificate is a world, a journal and a final checkpoint. The forger knows
the format and recomputes every hash, so only re-execution can expose a
false history. Rewritten premises can be self-consistent, so the verifier
brings its own digest of the world it is asking about (`trusted`). The untouched certificates must be accepted by both verifiers.
"""
import copy
import json
import subprocess
import sys
import tempfile
from collections import Counter, defaultdict
from concurrent.futures import ProcessPoolExecutor
from pathlib import Path

from kernel_ref import digest, verify


def reseal(cert):
    chain = digest(cert["spec"])
    for seq, entry in enumerate(cert["entries"], 1):
        entry["seq"] = seq
        chain = entry["chain"] = digest([chain, seq, entry["command"], entry["events"]])
    point = cert["checkpoint"]
    point.update(spec_sha256=digest(cert["spec"]), seq=len(cert["entries"]), chain=chain, state_sha256=digest(point["state"]))
    return cert


def events(cert, name):
    return [e[name] for entry in cert["entries"] for e in entry["events"] if name in e]


def commands(cert, name):
    return [e["command"][name] for e in cert["entries"] if name in e["command"]]


def stocks(state):
    return [lot for site in state["sites"].values() for lots in site["lots"].values() for lot in lots]


def middle(items):
    return items[len(items) // 2]


# Every forgery edits the certificate in place; an empty selection raises
# IndexError and the case simply offers no such target.
def drop_entry(c): c["entries"].remove(middle([e for e in c["entries"] if e["events"]]))
def repeat_entry(c): c["entries"].insert(0, copy.deepcopy(middle([e for e in c["entries"] if e["events"]])))
def cut_tail(c): c["entries"].pop()
def raise_generation(c): middle(events(c, "asset_created"))["generation"] += 1
def improve_precision(c): middle(events(c, "asset_created"))["precision"] += 1
def cheaper_job(c): middle([e for e in events(c, "job_started") if e["energy"]])["energy"] -= 1
def faster_job(c): middle(events(c, "job_started"))["end"] -= 1
def ghost_tool(c): middle([s for s in commands(c, "start") if s["tools"]])["tools"][0] += 10**6
def bigger_cargo(c):
    leg = middle([leg for s in commands(c, "ship") for leg in s["legs"] if leg["resources"]])
    leg["resources"][sorted(leg["resources"])[0]] += 1
def early_arrival(c): middle(events(c, "shipped"))["arrives"] -= 1
def hide_failure(c):
    entry = middle([e for e in c["entries"] if any("asset_failed" in x for x in e["events"])])
    entry["events"] = [x for x in entry["events"] if "asset_failed" not in x]
def hide_disturbance(c): c["spec"]["hidden"]["disturbances"].pop(0)
def richer_start(c): middle(list(c["spec"]["sites"].values()))["energy_inflow"] += 1
def stock_from_nothing(c): middle(stocks(c["checkpoint"]["state"]))["qty"] += 1
def better_grade(c): middle([x for x in stocks(c["checkpoint"]["state"]) if x["grade"] < 1000])["grade"] += 1
def forget_waste(c): middle([s for s in c["checkpoint"]["state"]["sites"].values() if s["waste_g"]])["waste_g"] -= 1
def renew_machine(c):
    worn = [a for a in c["checkpoint"]["state"]["assets"].values() if a["health"] < a["max_health"]]
    middle(worn)["health"] += 1
def younger_lineage(c): middle([a for a in c["checkpoint"]["state"]["assets"].values()])["generation"] += 1
def approve_design(c):
    middle([d for d in c["checkpoint"]["state"]["designs"].values() if d["status"] != "validated"])["status"] = "validated"
def steal_machine(c):
    state = c["checkpoint"]["state"]
    machine = middle([a for a in state["assets"].values() if a["site"] and len(state["sites"]) > 1])
    machine["site"] = next(s for s in state["sites"] if s != machine["site"])


FORGERIES = [drop_entry, repeat_entry, cut_tail, raise_generation, improve_precision, cheaper_job, faster_job, ghost_tool,
             bigger_cargo, early_arrival, hide_failure, hide_disturbance, richer_start, stock_from_nothing, better_grade,
             forget_waste, renew_machine, younger_lineage, approve_design, steal_machine]


def forge(case):
    honest = dict(trusted=digest(case["spec"]), spec=case["spec"], entries=[a["entry"] for a in case["attempts"] if a["entry"]], checkpoint=case["checkpoint"])
    out = [("honest", case["seed"], honest)]
    for forgery in FORGERIES:
        fake = copy.deepcopy(honest)
        try:
            forgery(fake)
        except IndexError:
            continue
        out.append((forgery.__name__, case["seed"], reseal(fake)))
    torn = copy.deepcopy(honest)
    seal = middle(torn["entries"])["chain"]
    middle(torn["entries"])["chain"] = ("0" if seal[0] != "0" else "1") + seal[1:]
    return out + [("break_seal", case["seed"], torn)]


def reference_accepts(cert):
    if digest(cert["spec"]) != cert["trusted"]:
        return False
    try:
        verify(cert["spec"], cert["entries"], cert["checkpoint"], audit_every=10**9)
        return True
    except Exception:  # a certificate that crashes the verifier is not accepted
        return False


def main():
    cases = [json.loads(line) for path in sorted(Path(sys.argv[1]).glob("shard-*.jsonl")) for line in path.open()]
    certs = [c for case in sorted(cases, key=lambda c: c["seed"]) for c in forge(case)]
    with ProcessPoolExecutor(max_workers=6) as pool, tempfile.NamedTemporaryFile("w", suffix=".jsonl") as f:
        f.writelines(json.dumps(c) + "\n" for _, _, c in certs)
        f.flush()
        reference = pool.map(reference_accepts, [c for _, _, c in certs], chunksize=16)
        lines = subprocess.run([sys.argv[2], "verify", f.name], capture_output=True, text=True, check=True).stdout.splitlines()
        reference = list(reference)
    assert len(lines) == len(certs) == len(reference), "one verdict per certificate"
    # What the rule about premises is for: these replay without a contradiction.
    premises = {"hide_disturbance", "richer_start"}
    with ProcessPoolExecutor(max_workers=6) as pool:
        rewritten = [{**c, "trusted": digest(c["spec"])} for name, _, c in certs if name in premises]
        consistent = sum(pool.map(reference_accepts, rewritten, chunksize=16))
    tried, wrong = Counter(), defaultdict(list)
    for (name, seed, _), ours, line in zip(certs, reference, lines):
        kernel = line.startswith("accepted ")
        tried[name] += 1
        if (ours, kernel) != (name == "honest", name == "honest"):
            wrong[name].append(dict(seed=seed, reference=ours, kernel=line[:120]))
    print(json.dumps(dict(schema="poie.iccr3-tamper/1", honest=tried.pop("honest"), forged=sum(tried.values()),
                          by_forgery=dict(sorted(tried.items())), misjudged=wrong,
                          consistent_if_premises_were_not_pinned=consistent), indent=1))


if __name__ == "__main__":
    main()
