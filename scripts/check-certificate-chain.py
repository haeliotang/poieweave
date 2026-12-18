#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
"""ICCR-III Gate 0 certificate-chain completeness check.

Unlike the per-version verifiers (hash-only over entries present in the current
index), this check requires: an unchanged, pinned set of 41 claims per version;
every index entry present in its freeze map; a valid predecessor link to the
previous version's certificate; and an unchanged manifest digest of the chain.
"""
from __future__ import annotations
import hashlib, json, sys
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
MANIFEST = ROOT / "audit/iccr3/round1/cert-chain-manifest.json"
VERSIONS = list(range(41, 58))


def sha(path: Path) -> str:
    return hashlib.sha256(path.read_bytes()).hexdigest()


def freeze_for(version: int) -> Path:
    matches = sorted((ROOT / "audit/iccr2").glob(f"phase*/historical/v{version}-certificate-hashes.json"))
    if len(matches) != 1:
        raise SystemExit(f"expected exactly one freeze file for v{version}, found {len(matches)}")
    return matches[0]


def build() -> dict:
    versions = {}
    claims = None
    for version in VERSIONS:
        index_path = ROOT / f"docs/research/canonical-claim-certificate-index-v{version}.json"
        index = json.loads(index_path.read_text())
        entries = index.get("certificates", [])
        if len(entries) != 41:
            raise SystemExit(f"v{version} index has {len(entries)} entries, expected 41")
        version_claims = sorted(entry["claim"] for entry in entries)
        if claims is None:
            claims = version_claims
        if version_claims != claims:
            raise SystemExit(f"v{version} claim set differs from v41")
        cert_hashes = {}
        pred_hashes = {}
        for entry in entries:
            cert_path = ROOT / entry["certificate"]
            if not cert_path.is_file():
                raise SystemExit(f"v{version} missing certificate {entry['certificate']}")
            cert = json.loads(cert_path.read_text())
            if cert.get("version") != version:
                raise SystemExit(f"v{version} certificate version field mismatch: {entry['certificate']}")
            if sorted(cert.get("claims", [])) != [entry["claim"]]:
                raise SystemExit(f"v{version} certificate claim mismatch: {entry['certificate']}")
            cert_hashes[entry["certificate"]] = sha(cert_path)
            pred_path = cert.get("predecessor", {}).get("path", "")
            if version > 41:
                expected = f"experiments/certificate-canonical-{entry['claim'].lower()}-v{version - 1}/certificate.json"
                if pred_path != expected:
                    raise SystemExit(f"v{version} {entry['claim']} predecessor path {pred_path} != {expected}")
                predecessor = ROOT / pred_path
                if not predecessor.is_file():
                    raise SystemExit(f"v{version} {entry['claim']} missing predecessor {pred_path}")
                if cert["predecessor"].get("sha256") != sha(predecessor):
                    raise SystemExit(f"v{version} {entry['claim']} predecessor hash mismatch")
                pred_hashes[entry["claim"]] = cert["predecessor"]["sha256"]
        if version <= 56:
            freeze = json.loads(freeze_for(version).read_text())["sha256"]
            if set(freeze) != set(cert_hashes):
                missing = sorted(set(cert_hashes) - set(freeze))
                extra = sorted(set(freeze) - set(cert_hashes))
                raise SystemExit(f"v{version} freeze/index membership mismatch: missing={missing[:3]} extra={extra[:3]}")
            for path, digest in cert_hashes.items():
                if freeze[path] != digest:
                    raise SystemExit(f"v{version} freeze hash mismatch for {path}")
        versions[str(version)] = {
            "index_sha256": sha(index_path),
            "claims": version_claims,
            "certificate_sha256": cert_hashes,
            "predecessor_sha256": pred_hashes,
        }
    return {"schema": "poie.iccr3-cert-chain-manifest/1", "versions": versions}


def main(argv):
    current = build()
    if "--write-manifest" in argv:
        MANIFEST.parent.mkdir(parents=True, exist_ok=True)
        MANIFEST.write_text(json.dumps(current, indent=2, sort_keys=True) + "\n")
        print(f"wrote {MANIFEST.relative_to(ROOT)}: {len(VERSIONS)} versions, 41 claims each")
        return 0
    if not MANIFEST.is_file():
        raise SystemExit(f"missing pinned manifest {MANIFEST}; run with --write-manifest at audited baseline")
    pinned = json.loads(MANIFEST.read_text())
    if current != pinned:
        for version in current["versions"]:
            if current["versions"][version] != pinned.get("versions", {}).get(version):
                raise SystemExit(f"certificate chain differs from pinned manifest at v{version}")
        raise SystemExit("certificate chain manifest mismatch")
    print(f"ok certificate chain: {len(VERSIONS)} versions, 41 claims each, pinned manifest matches")
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
