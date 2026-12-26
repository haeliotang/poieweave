#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Check the source tree against security/crypto-inventory.json.

Fails when
- a file uses cryptography that no inventory asset covers, or an asset lists a
  file that no longer uses it;
- a forbidden pattern (weak algorithm, home-made primitive, key in source,
  disabled TLS verification, early-exit comparison, unregistered library)
  appears outside a declared exception, or more often than the exception allows;
- the cryptographic crates in a Cargo.lock differ from the inventory.

This is a text scan. It finds known patterns; it does not prove their absence.

Usage: python3 scripts/check-crypto-policy.py [--write-locked] [repo-root]
`--write-locked` rewrites only the recorded crate versions. Review that diff.
"""
import fnmatch
import json
import re
import subprocess
import sys
import tomllib
from pathlib import Path

INVENTORY = "security/crypto-inventory.json"
SUFFIXES = {".rs", ".py", ".sh", ".yml", ".yaml", ".ts", ".tsx", ".js", ".mjs"}
# These two files contain the patterns themselves.
SELF = {"scripts/check-crypto-policy.py", "scripts/test_check_crypto_policy.py"}

DETECTORS = {
    "sha256": r"\bsha2::|\bsha256_of\(|\bhashlib\.sha256\b",
    "hmac": r"\bhmac_sha256\(|\bring::hmac\b|\bIdentityToken::sign\(",
    "pbkdf2": r"\bpbkdf2::",
    "ed25519": r"\bED25519\b",
    "rsa": r"rsa_keygen_bits|algorithm[\", ]+RSA",
    "tls": r"\brustls::|\bureq::tls\b",
    "os-random": r"\bgetrandom::|\bSystemRandom\b",
    "secret-store": r"\bimpl SecretStore for SystemSecretStore\b|\bsecrets\.(?:get|set)\(",
}

FORBIDDEN = {
    "weak-hash": r"hashlib\.(?:md5|sha1|new)\b|\b(?:md5|sha1|md_5)::|\b(?:Md5|Sha1)::|(?:dgst|openssl).*[\" ]-(?:md5|sha1)\b|createHash\(",
    "weak-cipher": r"\b(?:des|rc4|blowfish|ecb)::|MODE_ECB|aes-\d+-ecb",
    "homemade-primitive": r"(?i)0x428a_?2f98|0xd76a_?a478|0x5a82_?7999|0x6a09_?e667|\^\s*0x36\b|\^\s*0x5c\b",
    "key-in-source": r"b\"[^\"]*key\\x1f\"|BEGIN (?:[A-Z]+ )?PRIVATE KEY",
    "tls-verification-off": r"danger_accept_invalid|disable_verification\(true\)|verify\s*=\s*False|_create_unverified_context|CERT_NONE|rejectUnauthorized:\s*false|NODE_TLS_REJECT_UNAUTHORIZED",
    "early-exit-comparison": r"[!=]=\s*(?:\w+\.)+(?:signature|mac|hmac)\b(?!\()|\.(?:signature|mac|hmac)\s*[!=]=",
    "unregistered-library": r"\b(?:blake2|blake3|aes|aes_gcm|chacha20poly1305|rsa|p256|p384|k256|ed25519_dalek|x25519_dalek|openssl|sha3|argon2|scrypt|bcrypt|aws_lc_rs|ml_kem|ml_dsa)::"
    r"|^\s*(?:import|from)\s+(?:Crypto|cryptography|nacl|rsa|hmac|secrets|ssl|jwt)\b"
    r"|crypto\.subtle|crypto-js|node:crypto",
}

CRYPTO_CRATE = re.compile(
    r"^(?:sha\d?|sha1|sha3|md-?5|md4|hmac|digest|crypto-common|subtle|pbkdf2|argon2|scrypt|bcrypt|ring|rustls.*|webpki.*"
    r"|aws-lc.*|openssl.*|native-tls|getrandom|rand.*|ed25519.*|x25519.*|curve25519.*|ecdsa|p256|p384|k256|rsa|signature"
    r"|aes.*|chacha.*|poly1305|blake.*|cipher|aead|ml-kem|ml-dsa|slh-dsa|pqcrypto.*|security-framework.*|schannel|zeroize)$"
)


def tracked(root: Path) -> list[str]:
    done = subprocess.run(
        ["git", "ls-files", "-co", "--exclude-standard", "-z"], cwd=root, capture_output=True, text=True
    )
    if done.returncode == 0:
        names = [name for name in done.stdout.split("\0") if name]
    else:
        names = [path.relative_to(root).as_posix() for path in root.rglob("*") if path.is_file()]
    return sorted(name for name in names if Path(name).suffix in SUFFIXES and name not in SELF and (root / name).is_file())


def locked_crates(root: Path, lock: str) -> dict[str, list[str]]:
    found: dict[str, list[str]] = {}
    for package in tomllib.loads((root / lock).read_text())["package"]:
        if CRYPTO_CRATE.match(package["name"]):
            found.setdefault(package["name"], []).append(package["version"])
    return {name: sorted(versions) for name, versions in sorted(found.items())}


def check(root: Path, inventory: dict) -> list[str]:
    problems = []
    detectors = {name: re.compile(pattern, re.MULTILINE) for name, pattern in DETECTORS.items()}
    forbidden = {name: re.compile(pattern, re.MULTILINE) for name, pattern in FORBIDDEN.items()}
    used: dict[str, set[str]] = {name: set() for name in detectors}
    violations: dict[tuple[str, str], int] = {}
    for name in tracked(root):
        text = (root / name).read_text(encoding="utf-8", errors="replace")
        for detector, pattern in detectors.items():
            if pattern.search(text):
                used[detector].add(name)
        for rule, pattern in forbidden.items():
            count = len(pattern.findall(text))
            if count:
                violations[(rule, name)] = count

    for detector, files in used.items():
        globs = [glob for asset in inventory["assets"] if detector in asset["detected_as"] for glob in asset["files"]]
        for name in sorted(files):
            if not any(fnmatch.fnmatchcase(name, glob) for glob in globs):
                problems.append(f"{name}: uses {detector}, which no inventory asset covers")
    for asset in inventory["assets"]:
        for detector in asset["detected_as"]:
            if detector not in detectors:
                problems.append(f"asset {asset['id']}: unknown detector {detector}")
        hits = set().union(*(used.get(detector, set()) for detector in asset["detected_as"]))
        for glob in asset["files"]:
            if not any(fnmatch.fnmatchcase(name, glob) for name in hits):
                problems.append(f"asset {asset['id']}: {glob} no longer uses {'/'.join(asset['detected_as'])}")

    allowed: dict[tuple[str, str], int] = {}
    for exception in inventory["exceptions"]:
        for field in ("id", "reason", "exit_condition"):
            if not exception.get(field):
                problems.append(f"exception {exception.get('id', '?')}: missing {field}")
        for entry in exception["allows"]:
            allowed[(entry["rule"], entry["file"])] = entry["count"]
    for key in sorted(violations.keys() | allowed.keys()):
        actual, permitted = violations.get(key, 0), allowed.get(key, 0)
        if actual > permitted:
            problems.append(f"{key[1]}: {actual} × {key[0]}, {permitted} allowed by an exception")
        elif actual < permitted:
            problems.append(f"{key[1]}: exception allows {permitted} × {key[0]} but only {actual} remain; tighten it")

    for lock, recorded in inventory["locked_crates"].items():
        actual = locked_crates(root, lock)
        for name in sorted(actual.keys() | recorded.keys()):
            if actual.get(name) != recorded.get(name):
                problems.append(f"{lock}: {name} is {actual.get(name)}, inventory says {recorded.get(name)}")
    return problems


def main(argv: list[str]) -> int:
    write = "--write-locked" in argv
    rest = [arg for arg in argv if arg != "--write-locked"]
    root = Path(rest[0] if rest else ".").resolve()
    path = root / INVENTORY
    inventory = json.loads(path.read_text(encoding="utf-8"))
    if write:
        inventory["locked_crates"] = {lock: locked_crates(root, lock) for lock in inventory["locked_crates"]}
        path.write_text(json.dumps(inventory, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    problems = check(root, inventory)
    for problem in problems:
        print(f"error: {problem}", file=sys.stderr)
    if problems:
        return 1
    print(f"ok crypto policy: {len(inventory['assets'])} assets, {len(inventory['exceptions'])} exceptions")
    return 0


if __name__ == "__main__":
    raise SystemExit(main(sys.argv[1:]))
