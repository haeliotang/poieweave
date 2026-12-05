#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
import json,sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parent)); from two_site_tcp import Site,prepare_both,commit_both,call
R=Path(__file__).resolve().parents[2]; rows={}
# 1. both sites prepare+commit
a,b=Site(),Site(); lease=prepare_both(a,b,'t1'); rows['both_sites_commit']={'detected':lease is not None and commit_both(a,b,'t1',lease[0])}; a.close(); b.close()
# 2. partitioned secondary -> prepare fails closed
a,b=Site(),Site(); b.reachable=False; rows['partition_secondary_blocks']={'detected':prepare_both(a,b,'t2') is None}; a.close(); b.close()
# 3. takeover invalidates old generation
a,b=Site(),Site(); lease=prepare_both(a,b,'old'); call(b,{'op':'takeover','token':'new'}); rows['old_token_fenced']={'detected':not commit_both(a,b,'old',lease[0])}; a.close(); b.close()
out={'schema':'poie.s5v-p63-tcp-lease/1','results':rows,'all_passed':all(v['detected'] for v in rows.values())}
(R/'audit/phase63/results.json').write_text(json.dumps(out,indent=2)+'\n'); print(out['all_passed'],rows)
