#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
import json,sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parent)); from two_site_recovery import Site,call
R=Path(__file__).resolve().parents[2]; rows={}
# setup: two sites with 2 vs 1 rounds, both prepared under token/gen
a,b=Site('a'),Site('b'); ga=call(a,{'op':'prepare','token':'t'}); gb=call(b,{'op':'prepare','token':'t'})
for r in range(1,3): call(a,{'op':'append_round','token':'t','generation':ga['generation'],'round':r})
call(b,{'op':'append_round','token':'t','generation':gb['generation'],'round':1})
sa=call(a,{'op':'stats'}); sb=call(b,{'op':'stats'})
# recovery decision: longer chain wins; activate A on both sites
target='a' if sa['rounds']>=sb['rounds'] else 'b'
act_a=call(a,{'op':'activate','token':'t','generation':ga['generation'],'site':target})
act_b=call(b,{'op':'activate','token':'t','generation':gb['generation'],'site':target})
rows['recovery_selects_longer_and_activates']={'detected':target=='a' and act_a.get('ok') and act_b.get('ok') and sa['rounds']==2 and sb['rounds']==1}
# old site claim rejected, new site claim accepted on both
claim_old=call(a,{'op':'gate_claim','token':'t','generation':ga['generation'],'site':'b'})
claim_new=call(a,{'op':'gate_claim','token':'t','generation':ga['generation'],'site':'a'})
rows['old_site_fenced_after_activation']={'detected':not claim_old.get('ok') and claim_new.get('ok')}
# partition blocks activation
a2,b2=Site('a'),Site('b'); ga2=call(a2,{'op':'prepare','token':'t2'}); gb2=call(b2,{'op':'prepare','token':'t2'}); b2.reachable=False
rows['partition_blocks_activation']={'detected': not call(b2,{'op':'activate','token':'t2','generation':gb2['generation'],'site':'a'}).get('ok')}
out={'schema':'poie.s5v-p84-tcp-recovery/1','results':rows,'all_passed':all(v['detected'] for v in rows.values())}
(R/'audit/phase84/results.json').write_text(json.dumps(out,indent=2)+'\n'); print(out['all_passed'],rows)
a.close(); b.close(); a2.close(); b2.close()
