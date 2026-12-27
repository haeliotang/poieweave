#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Infrastructure, budgets and waiting orders for the reference executor
(MODEL-SPEC, "Site limits" and "Orders").

A subclass for the same reason as `carrier_ref.py`. Importing this module makes
`kernel_ref.verify` use it; worlds without limits behave exactly as before.
Budgets are checked by weighing what is gone after a start, not by predicting
the bill as the kernel does.
"""
import json

import carrier_ref
import kernel_ref
from kernel_ref import Rejected, digest, need, only, verify  # noqa: F401


class Plant(carrier_ref.Plant):
    def __init__(self, spec):
        super().__init__(spec)
        self.orders = {}

    def export(self):
        out = super().export()
        if self.orders:
            out["orders"] = {str(k): v for k, v in self.orders.items()}
        return out

    # -- infrastructure ----------------------------------------------------
    def spare(self, site):
        """Units of every service at a site that nobody holds."""
        free = dict(self.spec["sites"][site].get("infrastructure", {}))
        for asset in self.assets.values():
            if asset["site"] == site and asset["status"] == "available":
                for service, n in self.spec["kinds"][asset["kind"]].get("provides", {}).items():
                    free[service] = free.get(service, 0) + n
        for job in self.jobs.values():
            if job["site"] == site:
                for service, n in self.spec["recipes"][job["recipe"]].get("occupies", {}).items():
                    free[service] = free.get(service, 0) - n
        return free

    def shed(self, site, lost, log):
        """Abort the newest holders of whatever has become too scarce."""
        while short := sorted(s for s, n in self.spare(site).items() if n < 0):
            holders = [i for i, j in self.jobs.items() if j["site"] == site
                       and self.spec["recipes"][j["recipe"]].get("occupies", {}).get(short[0], 0)]
            self.scrub(max(holders), lost, log)

    def breakdown(self, ident, cause, log):
        super().breakdown(ident, cause, log)
        if self.assets[ident]["site"]:
            self.shed(self.assets[ident]["site"], ident, log)

    def remove(self, ident, cause, log):
        site = self.assets[ident]["site"]
        mass = super().remove(ident, cause, log)
        before = self.sites[site]["waste_g"]
        self.shed(site, ident, log)
        if cause == "destroyed":
            # `strike` adds the result to the waste it read before this call.
            mass += self.sites[site]["waste_g"] - before
        return mass

    # -- budgets -----------------------------------------------------------
    def meters(self, site):
        """Running totals of everything a budget may meter."""
        place = self.sites[site]
        out = {"energy": -place["energy_ledger"]["used"]}
        for r in self.spec["resources"]:
            out[f"consume/{r}"] = sum(x["qty"] for x in place["lots"].get(r, []))
            out[f"extract/{r}"] = place["reserves"].get(r, 0)
        return out

    def book(self, site, before, recipe=None):
        after = self.meters(site)
        used = {m: before[m] - after[m] for m in before}
        if recipe is not None:
            used[f"start/{recipe}"] = 1
        spent = self.sites[site].get("spent", {})
        for meter, budget in self.spec["sites"][site]["budgets"].items():
            if used.get(meter, 0):
                spent[meter] = spent.get(meter, 0) + used[meter]
                need(spent[meter] <= budget["limit"], "over budget")
        if spent:
            self.sites[site]["spent"] = spent

    def begin(self, site, recipe, tools, target, design):
        need(site in self.sites, "no such site")
        free = self.spare(site)
        wanted = self.spec["recipes"][recipe].get("occupies", {})
        need(all(n <= free.get(service, 0) for service, n in wanted.items()), "infrastructure is taken")
        if not self.spec["sites"][site].get("budgets"):
            return super().begin(site, recipe, tools, target, design)
        saved, last, before = json.dumps(self.sites[site]), self.last_id, self.meters(site)
        events = super().begin(site, recipe, tools, target, design)
        try:
            self.book(site, before, recipe)
        except Rejected:
            self.sites[site] = json.loads(saved)
            del self.jobs[self.last_id]
            self.last_id = last
            raise
        return events

    def depart(self, leg):
        src = leg["from"]
        metered = self.spec["sites"].get(src, {}).get("budgets")
        used = self.sites[src]["energy_ledger"]["used"] if metered else 0
        event = super().depart(leg)
        if metered:
            # Cargo leaves the stock but is not consumed.
            self.book(src, {"energy": -used})
        need(all(n >= 0 for n in self.spare(src).values()), "cargo carries running jobs")
        return event

    # -- orders ------------------------------------------------------------
    def execute(self, command):
        (name, body), = command.items()
        if name == "cancel":
            need(body["order"] in self.orders, "no such order")
            del self.orders[body["order"]]
            return [dict(order_cancelled=dict(order=body["order"]))]
        if name != "order":
            return super().execute(command)
        site, recipe, target = body["site"], body["recipe"], body.get("target")
        need(site in self.sites and recipe in self.spec["sites"][site]["authorized"], "unauthorized")
        effect, _ = only(self.spec["recipes"][recipe]["effect"])
        need(effect != "research" and len(body["tools"]) == len(self.spec["recipes"][recipe]["uses"]), "malformed order")
        need((target is None) == (effect in ("transform", "build")), "target mismatch")
        order = self.fresh()
        self.orders[order] = dict(site=site, recipe=recipe, tools=body["tools"], target=target,
                                  design=body.get("design"), placed=self.now)
        log = [dict(order_placed=dict(order=order))]
        self.serve(log)
        return log

    def serve(self, log):
        """Oldest first; an asset someone waits for is not lent to a later order."""
        promised = set()
        for ident in sorted(self.orders):
            order = self.orders[ident]
            assets = set(order["tools"]) | ({order["target"]} - {None})
            if not assets & promised:
                try:
                    started = self.begin(order["site"], order["recipe"], order["tools"], order["target"], order["design"])
                except Rejected:
                    pass
                else:
                    del self.orders[ident]
                    log.append(dict(order_started=dict(order=ident, job=started[0]["job_started"]["job"])))
                    log.extend(started)
                    continue
            promised |= assets

    # -- time --------------------------------------------------------------
    def elapse(self, to):
        """While orders wait, or budgets run, time passes tick by tick; it
        otherwise jumps, which `kernel_ref` does already."""
        periodic = any(b["period"] for s in self.spec["sites"].values() for b in s.get("budgets", {}).values())
        if not periodic and not self.orders:
            return super().elapse(to)
        log = []
        while self.now < to:
            log += super().elapse(self.now + 1)
            self.serve(log)
        return log

    def accumulate(self, span):
        super().accumulate(span)
        # Budgets begin anew before anything else happens at that instant.
        for name, decl in self.spec["sites"].items():
            spent = self.sites[name].get("spent", {})
            for meter, budget in decl.get("budgets", {}).items():
                if budget["period"] and (self.now + span) % budget["period"] == 0:
                    spent.pop(meter, None)
            if not spent:
                self.sites[name].pop("spent", None)

    # -- books -------------------------------------------------------------
    def check_books(self):
        super().check_books()
        for name, decl in self.spec["sites"].items():
            assert all(n >= 0 for n in self.spare(name).values()), f"overloaded infrastructure at {name}"
            spent = self.sites[name].get("spent", {})
            assert all(0 < n <= decl["budgets"][m]["limit"] for m, n in spent.items()), f"overspent at {name}"
            if decl.get("budgets", {}).get("energy", {}).get("period") == 0:
                assert spent.get("energy", 0) == self.sites[name]["energy_ledger"]["used"], "unmetered energy"


def check_lineage(events):
    """`kernel_ref.check_lineage` for jobs that began as orders."""
    created, tools_of, waiting = {}, {}, {}
    for command, happened in events:
        if "start" in command:
            tools_of[happened[0]["job_started"]["job"]] = command["start"]["tools"]
        for event in happened:
            if "order_placed" in event:
                waiting[event["order_placed"]["order"]] = command["order"]["tools"]
            elif "order_started" in event:
                tools_of[event["order_started"]["job"]] = waiting.pop(event["order_started"]["order"])
            elif "asset_created" in event:
                e = event["asset_created"]
                parents = [created.get(t, 0) for t in tools_of[e["job"]]]
                assert e["generation"] == 1 + min(parents, default=0), "generation without a causal parent"
                created[e["asset"]] = e["generation"]
    return max(created.values(), default=0)


kernel_ref.Plant = Plant
kernel_ref.check_lineage = check_lineage

if __name__ == "__main__":
    kernel_ref.main()
