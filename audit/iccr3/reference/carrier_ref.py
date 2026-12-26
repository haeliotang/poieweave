#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Energy carriers for the reference executor (MODEL-SPEC, "Energy carriers").

`kernel_ref.py` is bound by hash to the round 45 registration, so the extension
is a subclass. Importing this module makes `kernel_ref.verify` use it; worlds
without carriers behave exactly as before.
"""
import json

import kernel_ref
from kernel_ref import PPM, Rejected, digest, need, verify  # noqa: F401


class Plant(kernel_ref.Plant):
    def __init__(self, spec):
        super().__init__(spec)
        self.content = {r: decl.get("energy", 0) for r, decl in spec["resources"].items()}
        for name, recipe in spec["recipes"].items():
            gained = self.charge(recipe["outputs"]) + recipe.get("releases", 0)
            gained -= self.charge(recipe["inputs"]) + self.charge(recipe["extracts"])
            assert gained <= recipe["energy"], f"{name} creates energy"
        self.received = self.held()

    def charge(self, amounts):
        return sum(self.content[r] * n for r, n in amounts.items())

    def held(self):
        """Energy stored at sites and in carriers, wherever they are."""
        total = 0
        for site in self.sites.values():
            total += site["energy"] + self.charge(site["reserves"])
        for place in [*self.sites.values(), *self.trips.values()]:
            total += sum(self.content[r] * lot["qty"] for r, lots in place["lots"].items() for lot in lots)
        return total

    def dispatch(self, legs):
        """All legs or none, saving only what departures can touch."""
        need(legs, "no consignment")
        origins = {leg["from"] for leg in legs if leg["from"] in self.sites}
        cargo = {a for leg in legs for a in leg.get("assets") or [] if a in self.assets}
        before = json.dumps([{s: self.sites[s] for s in origins}, sorted((a, self.assets[a]) for a in cargo)])
        trips, last = set(self.trips), self.last_id
        try:
            return [self.depart(leg) for leg in legs]
        except (Rejected, KeyError):
            sites, assets = json.loads(before)
            self.sites.update(sites)
            self.assets.update(map(tuple, assets))
            self.trips = {k: v for k, v in self.trips.items() if k in trips}
            self.last_id = last
            raise

    def finish(self, ident, log):
        job = self.jobs[ident]
        site, name = self.sites[job["site"]], job["site"]
        # Asset states before completion wear; a repaired or commissioned
        # machine already counts, a scrapped one no longer does.
        offered = self.spec["recipes"][job["recipe"]].get("releases", 0)
        if offered:
            fraction = self.spec["recipes"][job["recipe"]]["yield_ppm"] * (PPM - self.worst(name, "yield")) // PPM
            live = [a for a in self.assets.values() if a["site"] == name and a["status"] == "available"]
            ceiling = self.spec["sites"][name]["energy_store"]
            ceiling += sum(self.spec["kinds"][a["kind"]]["stores"] for a in live)
            released = min(offered * fraction // PPM, max(0, ceiling - site["energy"]))
            if released:
                site["energy"] += released
                site["energy_ledger"]["released"] = site["energy_ledger"].get("released", 0) + released
        super().finish(ident, log)

    def check_books(self):
        m = self.mass
        assert self.weigh() == m["initial_g"] + m["regenerated_g"] - m["exported_g"] - m["lost_g"], "mass"
        inflow = self.received
        for name, site in self.sites.items():
            e = site["energy_ledger"]
            balance = e["initial"] + e["generated"] + e.get("released", 0) - e["used"]
            assert site["energy"] == balance >= 0, f"energy at {name}"
            assert e["generated"] <= self.spec["sites"][name]["energy_inflow"] * self.now, "undeclared energy"
            assert all(n >= 0 for n in site["reserves"].values()), "negative reserve"
            assert all(lot["qty"] > 0 for lots in site["lots"].values() for lot in lots), "empty lot"
            inflow += e["generated"] + self.charge(site["regenerated"])
        assert self.held() <= inflow, "carriers created energy"


kernel_ref.Plant = Plant

if __name__ == "__main__":
    kernel_ref.main()
