#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Independent reference executor for ICCR-II native creation/lineage semantics.

This is a separate implementation (no Rust calls). It simulates a deterministic
sequential task group with capability providers, native creation and lineage.
"""
import json, sys

def main():
    scenario = json.load(open(sys.argv[1], encoding="utf-8"))
    inventory = {k: float(v) for k, v in scenario.get("initial_inventory", {}).items()}
    assets = {}
    providers = {}
    for asset in scenario.get("assets", []):
        assets[asset["id"]] = {
            "id": asset["id"],
            "kind": asset["kind"],
            "status": asset.get("status", "available").lower(),
            "provides": asset.get("provides", []),
        }
        for capability in asset.get("provides", []):
            providers.setdefault(capability, []).append(asset["id"])
    created = []
    repaired = []
    occupancy = []
    firings = []
    energy_j = 0.0
    now = 0.0
    for task_index, task in enumerate(scenario.get("tasks", [])):
        process = scenario["processes"][task["process"]]
        used = []
        for capability in process.get("requires_capabilities", []):
            candidates = [aid for aid in providers.get(capability, []) if assets.get(aid, {}).get("status") == "available"]
            if not candidates:
                print(json.dumps({"error": f"capability_missing:{capability}"}))
                return 1
            candidates.sort(reverse=True)
            provider = candidates[0]
            if provider not in used:
                used.append(provider)
        for occupied in process.get("occupies", []):
            if occupied not in used:
                used.append(occupied)
        for item in process.get("inputs", []):
            inventory[item["resource"]] = inventory.get(item["resource"], 0.0) - item["amount"]
            if item["resource"] == "electric-energy":
                energy_j += item["amount"]
            if inventory[item["resource"]] < -1e-9:
                print(json.dumps({"error": f"insufficient:{item['resource']}"}))
                return 1
        for item in process.get("outputs", []):
            inventory[item["resource"]] = inventory.get(item["resource"], 0.0) + item["amount"]
            if item["resource"] == "electric-energy":
                energy_j += item["amount"]
        for spec_index, creation in enumerate(process.get("creates", [])):
            for count_index in range(int(creation.get("count", 1))):
                aid = f"created-{task['process']}-p{task_index}-s0-{spec_index}-{count_index}"
                status = "available" if creation.get("verified_on_completion", False) else "unknown"
                assets[aid] = {"id": aid, "kind": creation["kind"], "status": status, "provides": creation.get("provides", [])}
                if status == "available":
                    for capability in creation.get("provides", []):
                        providers.setdefault(capability, []).append(aid)
                created.append({"id": aid, "kind": creation["kind"], "status": status, "parents": used, "at_s": now + float(task.get("duration_s", 0.0))})
        started_at = now
        now += float(task.get("duration_s", 0.0))
        completed_at = now
        occupancy.append({"process": task["process"], "assets": used, "start_s": started_at, "end_s": completed_at})
        for spec in process.get("repairs", []):
            for asset in assets.values():
                if asset["kind"] == spec["kind"] and asset["status"] == "failed":
                    asset["status"] = "available"
                    repaired.append({"id": asset["id"], "kind": asset["kind"], "status": "available", "at_s": completed_at})
                    break
        firings.append({"process": task["process"], "end_s": now})
    assets_out = [
        {
            "id": asset["id"],
            "kind": asset["kind"],
            "status": asset["status"],
            "provides": sorted(asset.get("provides", [])),
            "health": 1.0,
        }
        for asset in sorted(assets.values(), key=lambda a: a["id"])
    ]
    capabilities_out = {}
    for asset in assets_out:
        if asset["status"] != "available":
            continue
        for capability in asset["provides"]:
            capabilities_out.setdefault(capability, []).append(asset["id"])
    capabilities_out = {cap: sorted(ids) for cap, ids in sorted(capabilities_out.items())}
    print(json.dumps({"created": created, "repaired": repaired, "inventory": inventory, "firings": firings, "energy_j": energy_j, "occupancy": occupancy, "assets": assets_out, "capabilities": capabilities_out, "error": None}, sort_keys=True))
    return 0

if __name__ == "__main__":
    raise SystemExit(main())
