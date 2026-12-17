#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
import hashlib,json
from pathlib import Path
ROOT=Path(__file__).resolve().parent.parent
IDX=json.loads((ROOT/'docs/research/canonical-claim-certificate-index-v56.json').read_text())
H=json.loads((ROOT/'audit/iccr2/phase108/historical/v56-certificate-hashes.json').read_text())['sha256']
bad=[e['claim'] for e in IDX['certificates'] if hashlib.sha256((ROOT/e['certificate']).read_bytes()).hexdigest()!=H.get(e['certificate'])]
print('ok v56 historical certificates frozen: %d'%len(IDX['certificates']) if not bad else f'FAIL {bad[:5]}'); raise SystemExit(1 if bad else 0)
