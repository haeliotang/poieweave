#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Independent reference executor for `poie.iccr3-world/1`.

Written against audit/iccr3/MODEL-SPEC.md; shares no code with the Rust kernel.
It re-executes only the *commands* of a journal, derives every event itself,
and compares events, hash chain and final state. It also re-derives the mass,
energy and lineage books from the events alone.

Usage: kernel_ref.py SPEC.json JOURNAL.jsonl [CHECKPOINT.json]
"""
from __future__ import annotations

import hashlib
import json
import sys

PPM = 1_000_000


class Rejected(Exception):
    pass


def canon(value) -> str:
    return json.dumps(value, sort_keys=True, separators=(",", ":"), ensure_ascii=False)


def digest(value) -> str:
    return hashlib.sha256(canon(value).encode()).hexdigest()


def need(condition, message):
    if not condition:
        raise Rejected(message)


def only(effect):
    """`"transform"` or `{"build": {...}}` -> (name, arguments)."""
    if isinstance(effect, str):
        return effect, {}
    (name, body), = effect.items()
    return name, body


class Plant:
    def __init__(self, spec):
        self.spec = spec
        self.now = 0
        self.last_id = 0
        self.fired = 0
        self.lots, self.assets, self.jobs, self.trips, self.designs = {}, {}, {}, {}, {}
        self.mass = dict(initial_g=0, regenerated_g=0, exported_g=0, lost_g=0)
        self.sites = {}
        for name in sorted(spec["sites"]):
            decl = spec["sites"][name]
            stock = {}
            for res in sorted(decl["inventory"]):
                if decl["inventory"][res] > 0:
                    lot = dict(id=self.fresh(), qty=decl["inventory"][res], grade=decl["inventory_grade"], origin=0)
                    stock[res] = [lot]
            for seed in decl["assets"]:
                kind = spec["kinds"][seed["kind"]]
                self.assets[self.fresh()] = dict(
                    kind=seed["kind"], design=None, site=name, status="available", health=kind["life"],
                    max_health=kind["life"], precision=seed["precision"], generation=0, makers=[], made_by=0,
                    mass_g=kind["mass_g"])
            self.sites[name] = dict(
                energy=decl["energy"], energy_ledger=dict(initial=decl["energy"], generated=0, used=0),
                reserves={r: v["amount"] for r, v in decl["reserves"].items()}, lots=stock, waste_g=0,
                exported={}, regenerated={}, conditions=[], yield_carry={})
        self.mass["initial_g"] = self.weigh()

    # -- books -------------------------------------------------------------
    def fresh(self):
        self.last_id += 1
        return self.last_id

    def grams(self, amounts):
        return sum(self.spec["resources"][r]["mass_g"] * n for r, n in amounts.items())

    def weigh(self):
        total = 0
        for site in self.sites.values():
            total += site["waste_g"] + self.grams(site["reserves"])
            total += sum(self.grams({r: lot["qty"]}) for r, lots in site["lots"].items() for lot in lots)
        for trip in self.trips.values():
            total += sum(self.grams({r: lot["qty"]}) for r, lots in trip["lots"].items() for lot in lots)
        return total + sum(a["mass_g"] for a in self.assets.values()) + sum(j["mass_g"] for j in self.jobs.values())

    def check_books(self):
        m = self.mass
        assert self.weigh() == m["initial_g"] + m["regenerated_g"] - m["exported_g"] - m["lost_g"], "mass"
        for name, site in self.sites.items():
            e = site["energy_ledger"]
            assert site["energy"] == e["initial"] + e["generated"] - e["used"] >= 0, f"energy at {name}"
            assert e["generated"] <= self.spec["sites"][name]["energy_inflow"] * self.now, "undeclared energy"
            assert all(n >= 0 for n in site["reserves"].values()), "negative reserve"
            assert all(lot["qty"] > 0 for lots in site["lots"].values() for lot in lots), "empty lot"

    def export(self):
        text = lambda table: {str(k): v for k, v in table.items()}
        return dict(tick=self.now, next_id=self.last_id, next_disturbance=self.fired, sites=self.sites,
                    assets=text(self.assets), jobs=text(self.jobs), shipments=text(self.trips),
                    designs=self.designs, mass=self.mass)

    # -- derived quantities ------------------------------------------------
    def holders(self, asset):
        jobs = sum(asset in j["tools"] or j["target"] == asset for j in self.jobs.values())
        return jobs + sum(t["vehicle"] == asset for t in self.trips.values())

    def worst(self, site, what):
        return max((c["ppm"] for c in self.sites[site]["conditions"] if c["what"] == what), default=0)

    def rating(self, kind, design):
        base = self.spec["kinds"][kind]
        out = dict(life=base["life"], speed_pct=100, energy_pct=100, generates=base["generates"])
        record = self.designs.get(design) if design else None
        for axis in sorted(record["levels"]) if record else []:
            decl = base["axes"][axis]
            truth = self.spec["hidden"]["truth_pct"].get(f"{kind}/{axis}", 100)
            gain = decl["gain_pct"] * record["levels"][axis] * truth // 100
            effect = decl["effect"]
            if effect == "life":
                out["life"] = max(1, trunc(out["life"] * (100 + gain), 100))
            elif effect == "speed":
                out["speed_pct"] = max(10, out["speed_pct"] + gain)
            elif effect == "energy":
                out["energy_pct"] = max(10, out["energy_pct"] - gain)
            else:
                out["generates"] = max(0, trunc(out["generates"] * (100 + gain), 100))
        return out

    def room(self, site):
        size = lambda kind: self.spec["kinds"][kind]["space"]
        used = sum(size(a["kind"]) for a in self.assets.values() if a["site"] == site)
        for job in self.jobs.values():
            name, body = only(self.spec["recipes"][job["recipe"]]["effect"])
            if job["site"] == site and name == "build":
                used += size(body["kind"])
        used += sum(size(self.assets[a]["kind"]) for t in self.trips.values() if t["to"] == site for a in t["assets"])
        return self.spec["sites"][site]["space"] - used

    def road(self, src, dst):
        return next((x for x in self.spec["links"] if x["from"] == src and x["to"] == dst), None)

    def is_validated(self, design):
        return design is None or self.designs[design]["status"] == "validated"

    # -- commands ----------------------------------------------------------
    def execute(self, command):
        (name, body), = command.items()
        if name == "advance":
            need(body["to"] > self.now, "time must advance")
            return self.elapse(body["to"])
        if name == "ship":
            return self.dispatch(body["legs"])
        if name == "research":
            return self.research(body)
        effect, _ = only(self.spec["recipes"][body["recipe"]]["effect"])
        need(effect != "research", "research needs levels")
        return self.begin(body["site"], body["recipe"], body["tools"], body.get("target"), body.get("design"))

    def research(self, body):
        effect, arg = only(self.spec["recipes"][body["recipe"]]["effect"])
        need(effect == "research", "not research")
        name, levels, kind = body["design"], body["levels"], arg["kind"]
        need(name not in self.designs and levels, "design exists or is empty")
        need(all(d["kind"] != kind or d["levels"] != levels for d in self.designs.values()), "design is not new")
        axes = self.spec["kinds"][kind]["axes"]
        need(all(a in axes and 1 <= n <= axes[a]["max_level"] for a, n in levels.items()), "outside design space")
        parent = body.get("parent")
        need(parent is None or (parent in self.designs and self.designs[parent]["kind"] == kind), "unknown parent")
        events = self.begin(body["site"], body["recipe"], body["tools"], None, name)
        self.designs[name] = dict(kind=kind, levels=levels, status="researched", parent=parent, measured=None)
        return events

    def begin(self, site, recipe, tools, target, design):
        rec, decl = self.spec["recipes"][recipe], self.spec["sites"][site]
        effect, arg = only(rec["effect"])
        need(recipe in decl["authorized"], "unauthorized")
        need(len(tools) == len(rec["uses"]), "tool count")
        held = tools + ([target] if target is not None else [])
        need(len(set(held)) == len(held), "asset counted twice")
        ratings = []
        for ident, use in zip(tools, rec["uses"]):
            asset = self.assets.get(ident)
            need(asset and asset["site"] == site and asset["status"] == "available", "tool unavailable")
            kind = self.spec["kinds"][asset["kind"]]
            need(use["capability"] in kind["capabilities"], "tool incapable")
            need(asset["precision"] >= use["min_precision"], "tool imprecise")
            need(all(j["target"] != ident for j in self.jobs.values()), "tool is being worked on")
            need(self.holders(ident) < kind["slots"], "tool busy")
            ratings.append(self.rating(asset["kind"], asset["design"]))
        speed = min((r["speed_pct"] for r in ratings), default=100)
        intensity = max((r["energy_pct"] for r in ratings), default=100)
        operates = effect in ("commission", "repair", "scrap", "validate")
        need(operates == (target is not None), "target mismatch")
        if operates:
            asset = self.assets.get(target)
            need(asset and asset["kind"] == arg["kind"] and asset["site"] == site, "wrong target")
            need(self.holders(target) == 0, "target busy")
            status, known = asset["status"], self.is_validated(asset["design"])
            if effect == "commission":
                need(status == "uncommissioned" and known, "cannot commission")
            elif effect == "repair":
                fatigue = self.spec["kinds"][asset["kind"]]["fatigue"]
                need(status in ("available", "failed") and asset["max_health"] > fatigue, "beyond repair")
            elif effect == "validate":
                need(status == "uncommissioned" and not known, "nothing to validate")
            else:
                need(status != "in_transit", "in transit")
        bill, extra_g, energy = dict(rec["inputs"]), 0, rec["energy"]
        if design is not None and effect != "research":
            need(effect == "build", "recipe takes no design")
            pending = any(j["design"] == design and only(self.spec["recipes"][j["recipe"]]["effect"])[0] == "research"
                          for j in self.jobs.values())
            need(design in self.designs and not pending, "design unknown")
            record = self.designs[design]
            need(record["kind"] == arg["kind"], "design of another kind")
            for axis, level in record["levels"].items():
                decl_axis = self.spec["kinds"][arg["kind"]]["axes"][axis]
                extra = {r: n * level for r, n in decl_axis["added_inputs"].items()}
                extra_g += self.grams(extra)
                energy += decl_axis["added_energy"] * level
                for r, n in extra.items():
                    bill[r] = bill.get(r, 0) + n
        if effect == "build":
            need(self.room(site) >= self.spec["kinds"][arg["kind"]]["space"], "no space")
        energy = energy * intensity // 100
        place = self.sites[site]
        need(place["energy"] >= energy, "no energy")
        usable = lambda r: sum(x["qty"] for x in place["lots"].get(r, []) if x["grade"] >= rec["min_grade"])
        need(all(usable(r) >= n for r, n in bill.items()), "short input")
        need(all(place["reserves"].get(r, 0) >= n for r, n in rec["extracts"].items()), "reserve exhausted")

        place["energy"] -= energy
        place["energy_ledger"]["used"] += energy
        drawn = [x for r in sorted(bill) for x in self.draw(place["lots"], r, bill[r], rec["min_grade"])]
        for r, n in rec["extracts"].items():
            place["reserves"][r] -= n
        ident = self.fresh()
        end = self.now + -(-rec["duration"] * 100 // speed)
        self.jobs[ident] = dict(
            site=site, recipe=recipe, design=design, start=self.now, end=end, tools=list(tools), target=target,
            mass_g=self.grams(bill) + self.grams(rec["extracts"]), added_g=extra_g,
            input_grade=min((x["grade"] for x in drawn), default=1000), input_lots=[x["id"] for x in drawn])
        return [dict(job_started=dict(job=ident, end=end, energy=energy))]

    @staticmethod
    def draw(lots, resource, quantity, grade):
        """First in, first out among lots of sufficient grade."""
        taken, kept = [], []
        for lot in lots.get(resource, []):
            part = min(quantity, lot["qty"]) if grade is None or lot["grade"] >= grade else 0
            if part:
                taken.append({**lot, "qty": part})
                quantity -= part
            if lot["qty"] > part:
                kept.append({**lot, "qty": lot["qty"] - part})
        if kept:
            lots[resource] = kept
        else:
            lots.pop(resource, None)
        return taken

    def dispatch(self, legs):
        before = json.dumps([self.sites, sorted(self.assets.items()), sorted(self.trips.items()), self.last_id])
        need(legs, "no consignment")
        events = []
        try:
            for leg in legs:
                events.append(self.depart(leg))
        except Rejected:
            sites, assets, trips, self.last_id = json.loads(before)
            self.sites, self.assets, self.trips = sites, dict(map(tuple, assets)), dict(map(tuple, trips))
            raise
        return events

    def depart(self, leg):
        src, dst, truck = leg["from"], leg["to"], leg["vehicle"]
        goods, machines = leg.get("resources", {}), leg.get("assets", [])
        road = self.road(src, dst)
        need(road, "no link")
        need(all(c["what"] != f"link:{dst}" for c in self.sites[src]["conditions"]), "link interrupted")
        vehicle = self.assets.get(truck)
        need(vehicle and vehicle["site"] == src and vehicle["status"] == "available" and not self.holders(truck), "vehicle")
        need(len(set(machines)) == len(machines) and truck not in machines, "shipped twice")
        stock = self.sites[src]["lots"]
        need(all(n > 0 and sum(x["qty"] for x in stock.get(r, [])) >= n for r, n in goods.items()), "short cargo")
        cargo, space = self.grams(goods), 0
        for ident in machines:
            asset = self.assets.get(ident)
            need(asset and asset["site"] == src and asset["status"] == "available" and not self.holders(ident), "cargo asset")
            cargo += asset["mass_g"]
            space += self.spec["kinds"][asset["kind"]]["space"]
        need(0 < cargo <= self.spec["kinds"][vehicle["kind"]]["haul_g"], "cargo mass")
        need(self.room(dst) >= space, "destination full")
        energy = -(-cargo // 1000) * road["energy_per_kg"]
        need(self.sites[src]["energy"] >= energy, "no energy")
        self.sites[src]["energy"] -= energy
        self.sites[src]["energy_ledger"]["used"] += energy
        lots = {r: self.draw(stock, r, goods[r], None) for r in sorted(goods)}
        for ident in machines:
            self.assets[ident].update(status="in_transit", site="")
        trip = self.fresh()
        for r in sorted(lots):
            for lot in lots[r]:
                lot["id"] = self.fresh()
        arrives = self.now + road["delay"]
        self.trips[trip] = {"from": src, "to": dst, "arrives": arrives, "vehicle": truck, "lots": lots,
                            "assets": list(machines)}
        return dict(shipped=dict(shipment=trip, arrives=arrives))

    # -- time --------------------------------------------------------------
    def elapse(self, to):
        log, plan = [], self.spec["hidden"]["disturbances"]
        while self.now < to:
            marks = [to, (self.now // self.spec["epoch"] + 1) * self.spec["epoch"]]
            marks += [j["end"] for j in self.jobs.values()] + [t["arrives"] for t in self.trips.values()]
            marks += [c["until"] for s in self.sites.values() for c in s["conditions"]]
            if self.fired < len(plan):
                marks.append(plan[self.fired]["tick"])
            instant = min(marks)
            self.accumulate(instant - self.now)
            self.now = instant
            for site in self.sites.values():
                site["conditions"] = [c for c in site["conditions"] if c["until"] > instant]
            while self.fired < len(plan) and plan[self.fired]["tick"] == instant:
                self.strike(plan[self.fired], log)
            for trip in sorted(t for t in self.trips if self.trips[t]["arrives"] == instant):
                self.land(trip, log)
            for job in sorted(j for j in self.jobs if self.jobs[j]["end"] == instant):
                if job in self.jobs:
                    self.finish(job, log)
            if instant % self.spec["epoch"] == 0:
                for ident in sorted(self.assets):
                    self.erode(ident, self.spec["kinds"][self.assets[ident]["kind"]]["ageing"], "ageing", log)
        return log

    def accumulate(self, span):
        for name, decl in self.spec["sites"].items():
            site = self.sites[name]
            live = [a for a in self.assets.values() if a["site"] == name and a["status"] == "available"]
            supply = min(sum(self.rating(a["kind"], a["design"])["generates"] for a in live), decl["energy_inflow"])
            supply = supply * (PPM - self.worst(name, "energy")) // PPM
            ceiling = decl["energy_store"] + sum(self.spec["kinds"][a["kind"]]["stores"] for a in live)
            gain = min(supply * span, max(0, ceiling - site["energy"]))
            site["energy"] += gain
            site["energy_ledger"]["generated"] += gain
            for r, reserve in decl["reserves"].items():
                rate = reserve["regen"] * (PPM - self.worst(name, "regen")) // PPM
                gain = max(0, min(rate * span, reserve["capacity"] - site["reserves"][r]))
                if gain:
                    site["reserves"][r] += gain
                    site["regenerated"][r] = site["regenerated"].get(r, 0) + gain
                    self.mass["regenerated_g"] += self.grams({r: gain})

    def land(self, ident, log):
        trip = self.trips.pop(ident)
        stock = self.sites[trip["to"]]["lots"]
        for r, lots in trip["lots"].items():
            stock.setdefault(r, []).extend(lots)
        log.append(dict(arrived=dict(shipment=ident, tick=self.now)))
        for asset in trip["assets"]:
            self.assets[asset].update(status="available", site=trip["to"])
            if self.assets[asset]["health"] == 0:
                self.breakdown(asset, "ageing", log)
        self.erode(trip["vehicle"], 1, "haulage", log)

    def erode(self, ident, amount, cause, log):
        asset = self.assets.get(ident)
        if asset is None or asset["status"] == "failed" or not amount:
            return
        asset["health"] = max(0, asset["health"] - amount)
        if asset["health"] == 0 and asset["status"] != "in_transit":
            self.breakdown(ident, cause, log)

    def breakdown(self, ident, cause, log):
        self.assets[ident].update(status="failed", health=0)
        log.append(dict(asset_failed=dict(asset=ident, tick=self.now, cause=cause)))
        for job in sorted(j for j in self.jobs if ident in self.jobs[j]["tools"]):
            self.scrub(job, ident, log)

    def scrub(self, ident, asset, log):
        job = self.jobs.pop(ident)
        self.sites[job["site"]]["waste_g"] += job["mass_g"]
        if only(self.spec["recipes"][job["recipe"]]["effect"])[0] == "research":
            del self.designs[job["design"]]
        log.append(dict(job_aborted=dict(job=ident, recipe=job["recipe"], tick=self.now, asset=asset)))

    def remove(self, ident, cause, log):
        log.append(dict(asset_retired=dict(asset=ident, tick=self.now, cause=cause)))
        return self.assets.pop(ident)["mass_g"]

    def finish(self, ident, log):
        job = self.jobs.pop(ident)
        rec, name = self.spec["recipes"][job["recipe"]], job["site"]
        effect, arg = only(rec["effect"])
        site = self.sites[name]
        log.append(dict(job_completed=dict(job=ident, recipe=job["recipe"], tick=self.now)))
        fraction = rec["yield_ppm"] * (PPM - self.worst(name, "yield")) // PPM
        surge = self.worst(name, "wear")
        limits = [self.assets[t]["precision"] for t, u in zip(job["tools"], rec["uses"]) if u["sets_grade"]]
        grade = min(max(min(limits + [job["input_grade"]]) + rec["grade_delta"], 0), rec["max_grade"])
        rest = job["mass_g"]
        good = {r: self.settle(site, f"{job['recipe']}/{r}", rec["outputs"][r] * fraction) for r in rec["outputs"]}
        if effect == "build" and self.settle(site, f"{job['recipe']}/", fraction):
            asset = self.fresh()
            life = self.rating(arg["kind"], job["design"])["life"]
            generation = 1 + min((self.assets[t]["generation"] for t in job["tools"]), default=0)
            mass = self.spec["kinds"][arg["kind"]]["mass_g"] + job["added_g"]
            self.assets[asset] = dict(kind=arg["kind"], design=job["design"], site=name, status="uncommissioned",
                                      health=life, max_health=life, precision=grade, generation=generation,
                                      makers=job["tools"], made_by=ident, mass_g=mass)
            rest -= mass
            log.append(dict(asset_created=dict(asset=asset, job=ident, generation=generation, precision=grade)))
        elif effect == "commission":
            if self.assets[job["target"]]["status"] == "uncommissioned":
                self.assets[job["target"]]["status"] = "available"
                log.append(dict(asset_commissioned=dict(asset=job["target"], tick=self.now)))
        elif effect == "repair":
            asset = self.assets[job["target"]]
            asset["max_health"] -= self.spec["kinds"][arg["kind"]]["fatigue"]
            asset["health"] = min(asset["health"] + arg["restore"], asset["max_health"])
            asset["status"] = "available"
            log.append(dict(asset_repaired=dict(asset=job["target"], health=asset["health"],
                                                max_health=asset["max_health"])))
        elif effect == "scrap":
            rest += self.remove(job["target"], "scrapped", log)
        elif effect == "research":
            log.append(dict(design_researched=dict(design=job["design"])))
        elif effect == "validate":
            proto = self.assets[job["target"]]
            record = self.designs[proto["design"]]
            measured = self.rating(proto["kind"], proto["design"])
            record.update(status="validated", measured=measured)
            log.append(dict(design_validated=dict(design=proto["design"], measured=measured)))
        for r in sorted(rec["outputs"]):
            if not good[r]:
                continue
            rest -= self.grams({r: good[r]})
            if rec["exports"]:
                self.mass["exported_g"] += self.grams({r: good[r]})
                site["exported"][r] = site["exported"].get(r, 0) + good[r]
            else:
                lot = dict(id=self.fresh(), qty=good[r], grade=grade, origin=ident)
                site["lots"].setdefault(r, []).append(lot)
        assert rest >= 0, "matter created"
        site["waste_g"] += rest
        for tool, use in zip(job["tools"], rec["uses"]):
            self.erode(tool, -(-use["wear"] * (PPM + surge) // PPM), "use", log)

    @staticmethod
    def settle(site, key, ppm_units):
        """Whole good units now; the fraction is carried to the next batch."""
        whole, rest = divmod(site["yield_carry"].pop(key, 0) + ppm_units, PPM)
        if rest:
            site["yield_carry"][key] = rest
        return whole

    def strike(self, item, log):
        site, (what, arg) = self.sites[item["site"]], only(item["what"])
        log.append(dict(disturbed=dict(tick=self.now, index=self.fired)))
        self.fired += 1
        share = min(max(arg.get("ppm", 0), 0), PPM)
        if what in ("asset_failure", "asset_destruction"):
            oldest = arg.get("max_generation")
            hit = [i for i in sorted(self.assets) if self.assets[i]["site"] == item["site"]
                   and self.assets[i]["kind"] == arg["kind"]
                   and (oldest is None or self.assets[i]["generation"] <= oldest)
                   and (what == "asset_destruction" or self.assets[i]["status"] != "failed")][:max(0, arg["count"])]
            for ident in hit:
                if what == "asset_failure":
                    self.breakdown(ident, "disturbance", log)
                    continue
                for job in sorted(j for j in self.jobs if ident in self.jobs[j]["tools"] or self.jobs[j]["target"] == ident):
                    self.scrub(job, ident, log)
                if not self.holders(ident):
                    site["waste_g"] += self.remove(ident, "destroyed", log)
        elif what == "stock_loss":
            gone = sum(x["qty"] for x in site["lots"].get(arg["resource"], [])) * share // PPM
            self.draw(site["lots"], arg["resource"], gone, None)
            site["waste_g"] += self.grams({arg["resource"]: gone})
        elif what == "reserve_loss":
            gone = site["reserves"].get(arg["resource"], 0) * share // PPM
            if gone:
                site["reserves"][arg["resource"]] -= gone
                self.mass["lost_g"] += self.grams({arg["resource"]: gone})
        else:
            label = {"energy_drought": "energy", "yield_drop": "yield", "wear_surge": "wear",
                     "regen_drop": "regen"}.get(what) or f"link:{arg['to']}"
            level = PPM if what == "link_outage" else max(0, arg["ppm"]) if what == "wear_surge" else share
            site["conditions"].append(dict(what=label, ppm=level, until=self.now + max(1, arg["duration"])))


def trunc(a, b):
    """Integer division rounding towards zero."""
    return -(-a // b) if a < 0 else a // b


def check_lineage(events):
    """Re-derive generations from events alone: who made whom, and with what."""
    created, tools_of = {}, {}
    for command, happened in events:
        if "start" in command:
            tools_of[happened[0]["job_started"]["job"]] = command["start"]["tools"]
        for event in happened:
            if "asset_created" in event:
                e = event["asset_created"]
                parents = [created.get(t, 0) for t in tools_of[e["job"]]]
                assert e["generation"] == 1 + min(parents, default=0), "generation without a causal parent"
                created[e["asset"]] = e["generation"]
    return max(created.values(), default=0)


def verify(spec, entries, checkpoint=None, audit_every=200):
    plant, chain, seen = Plant(spec), digest(spec), []
    for index, entry in enumerate(entries):
        try:
            events = plant.execute(entry["command"])
        except Rejected as reason:
            raise AssertionError(f"entry {entry['seq']}: kernel accepted what the reference rejects: {reason}")
        assert events == entry["events"], f"entry {entry['seq']}: events diverge"
        chain = digest([chain, entry["seq"], entry["command"], events])
        assert entry["seq"] == index + 1 and chain == entry["chain"], f"entry {entry['seq']}: chain broken"
        seen.append((entry["command"], events))
        if index % audit_every == 0:
            plant.check_books()
    plant.check_books()
    state = plant.export()
    if checkpoint is not None:
        assert checkpoint["state"] == state, "final state diverges"
        assert checkpoint["state_sha256"] == digest(state) and checkpoint["chain"] == chain, "checkpoint digest"
        assert checkpoint["spec_sha256"] == digest(spec), "checkpoint of another world"
    return dict(entries=len(entries), tick=plant.now, state_sha256=digest(state), max_generation=check_lineage(seen))


def main():
    with open(sys.argv[1]) as f:
        spec = json.load(f)
    with open(sys.argv[2]) as f:
        entries = [json.loads(line) for line in f]
    checkpoint = json.load(open(sys.argv[3])) if len(sys.argv) > 3 else None
    try:
        print(json.dumps(dict(verdict="AGREE", **verify(spec, entries, checkpoint))))
    except AssertionError as problem:
        print(json.dumps(dict(verdict="DIVERGE", reason=str(problem))))
        sys.exit(1)


if __name__ == "__main__":
    main()
