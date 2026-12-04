#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
import json,random,subprocess,sys,tempfile
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parent)); from capacity_oracle import schedule
R=Path(__file__).resolve().parents[2]; BIN=R/'target/debug/poie-s5v-n33-dag-schedule'
def gen(seed):
    rnd=random.Random(seed); n=rnd.choice([4,6,8,10]); resources=[f'r{i}' for i in range(rnd.choice([2,3]))]; capacities=[rnd.choice([1,2,3]) for _ in resources]
    tasks=[]
    for i in range(n):
        preds=[j for j in range(i) if rnd.random()<0.35]
        tasks.append({'id':f't{i}','duration_s':rnd.choice([1.0,2.0,3.0]),'resources':rnd.sample(resources,rnd.choice([1,min(2,len(resources))])),'predecessors':preds})
    return tasks,resources,capacities
def canonical(tasks,resources,capacities):
    with tempfile.NamedTemporaryFile('w',suffix='.json',delete=False) as f:
        json.dump({'tasks':tasks,'resources':resources,'capacities':capacities},f); path=f.name
    r=subprocess.run([str(BIN),path],capture_output=True,text=True); Path(path).unlink()
    return r.returncode,json.loads(r.stdout) if r.stdout.strip() else None
rows=[]
for seed in range(35064,35128):
    tasks,resources,capacities=gen(seed); expect=schedule(tasks,resources,capacities); rc,actual=canonical(tasks,resources,capacities)
    diffs=[]
    if rc!=0 or not actual or not actual.get('ok'): diffs.append('execution')
    else:
        got={s['id']:(s['start_s'],s['end_s']) for s in actual['steps']}
        for tid in expect['start']:
            if abs(got[tid][0]-expect['start'][tid])>1e-6 or abs(got[tid][1]-expect['end'][tid])>1e-6: diffs.append(tid)
        if abs(actual['makespan_s']-expect['makespan_s'])>1e-6: diffs.append('makespan')
    rows.append({'seed':seed,'capacities':capacities,'diffs':diffs,'classification':'ACCEPTED' if not diffs else 'UNRESOLVED'})
out={'schema':'poie.s5v-p35-capacity-crosscheck/1','cases':len(rows),'rows':rows,'unresolved':sum(1 for r in rows if r['classification']!='ACCEPTED')}
(R/'audit/phase35/held-out/capacity.json').write_text(json.dumps(out,indent=2)+'\n'); print(out['cases'],out['unresolved'])
