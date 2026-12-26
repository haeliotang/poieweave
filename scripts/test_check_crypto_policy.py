# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Planted violations must be reported; the clean fixture must pass."""
import importlib.util
import tempfile
import unittest
from pathlib import Path

SPEC = importlib.util.spec_from_file_location("policy", Path(__file__).with_name("check-crypto-policy.py"))
policy = importlib.util.module_from_spec(SPEC)
SPEC.loader.exec_module(policy)

LOCK = '[[package]]\nname = "sha2"\nversion = "0.10.9"\n'


class PolicyTest(unittest.TestCase):
    def setUp(self):
        directory = tempfile.TemporaryDirectory()
        self.addCleanup(directory.cleanup)
        self.root = Path(directory.name)
        self.write("good.rs", "use sha2::Sha256;\n")
        self.write("Cargo.lock", LOCK)
        self.inventory = {
            "assets": [{"id": "hash", "detected_as": ["sha256"], "files": ["good.rs"]}],
            "exceptions": [],
            "locked_crates": {"Cargo.lock": {"sha2": ["0.10.9"]}},
        }

    def write(self, name, text):
        (self.root / name).write_text(text, encoding="utf-8")

    def problems(self):
        return policy.check(self.root, self.inventory)

    def test_clean_tree_passes(self):
        self.assertEqual(self.problems(), [])

    def test_each_forbidden_rule_fires(self):
        planted = {
            "weak-hash": ["import hashlib\nhashlib.md5(b'')", "h = hashlib.sha1(x)", "h = hashlib.new('md5')"],
            "weak-cipher": ["AES.new(k, AES.MODE_ECB)", "openssl enc -aes-128-ecb"],
            "homemade-primitive": ["K = [0x428a2f98]", "k = b ^ 0x36", "h0 = 0x6A09E667"],
            "key-in-source": ['h.update(b"some-issuer-key\\x1f")', "-----BEGIN PRIVATE KEY-----"],
            "tls-verification-off": ["requests.get(u, verify=False)", "ctx.verify_mode = ssl.CERT_NONE"],
            "early-exit-comparison": ["if expected != token.signature {", "a.mac == b", "x == vote.mac"],
            "unregistered-library": ["from cryptography import x509", "import hmac", "await crypto.subtle.digest(a)"],
        }
        self.assertEqual(set(planted), set(policy.FORBIDDEN))
        for rule, samples in planted.items():
            for sample in samples:
                with self.subTest(rule=rule, sample=sample):
                    self.write("bad.py", sample + "\n")
                    self.assertTrue(any(rule in problem for problem in self.problems()))

    def test_unlisted_use_and_stale_entry_are_reported(self):
        self.write("new.rs", "use sha2::Digest;\n")
        self.assertTrue(any("new.rs: uses sha256" in problem for problem in self.problems()))
        (self.root / "new.rs").unlink()
        self.write("good.rs", "// nothing left\n")
        self.assertTrue(any("no longer uses" in problem for problem in self.problems()))

    def test_exception_covers_only_its_count(self):
        self.inventory["exceptions"] = [
            {
                "id": "EX",
                "reason": "r",
                "exit_condition": "e",
                "allows": [{"rule": "homemade-primitive", "file": "mac.rs", "count": 1}],
            }
        ]
        self.write("mac.rs", "a ^ 0x36;\n")
        self.assertEqual(self.problems(), [])
        self.write("mac.rs", "a ^ 0x36; a ^ 0x5c;\n")
        self.assertTrue(any("2 × homemade-primitive" in problem for problem in self.problems()))
        self.write("mac.rs", "\n")
        self.assertTrue(any("tighten it" in problem for problem in self.problems()))
        del self.inventory["exceptions"][0]["exit_condition"]
        self.assertTrue(any("missing exit_condition" in problem for problem in self.problems()))

    def test_crypto_crate_changes_are_reported(self):
        self.write("Cargo.lock", LOCK.replace("0.10.9", "0.11.0"))
        self.assertTrue(any("sha2 is ['0.11.0']" in problem for problem in self.problems()))
        self.write("Cargo.lock", LOCK + '[[package]]\nname = "md-5"\nversion = "0.10.6"\n')
        self.assertTrue(any("md-5" in problem for problem in self.problems()))


if __name__ == "__main__":
    unittest.main()
