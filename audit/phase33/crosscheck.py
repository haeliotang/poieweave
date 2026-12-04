#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
import json,random,subprocess,sys,tempfile,time
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parent)); from oracle import schedule
R=Path(__file__).resolve().parents[2]; BIN=R/'target/debug/poie-s5v-n33-dag-schedule'
def gen(seed):
    rnd=random.Random(seed); n=rnd.choice([3,4,6,8,10]); resources=[f'r{i}' for i in range(rnd.choice([2,3,4]))]
    tasks=[]
    for i in range(n):
        preds=[j for j in range(i) if rnd.random()<0.35]
        req=rnd.sample(resources,rnd.choice([1,min(2,len(resources))]))
        tasks.append({'id':f't{i}','duration_s':rnd.choice([1.0,2.0,3.0,5.0]),'resources':req,'predecessors':preds})
    return tasks,resources
def canonical(tasks,resources):
    with tempfile.NamedTemporaryFile('w',suffix='.json',delete=False) as f:
        json.dump({'tasks':tasks,'resources':resources},f); path=f.name
    r=subprocess.run([str(BIN),path],capture_output=True,text=True); Path(path).unlink()
    return r.returncode,json.loads(r.stdout) if r.stdout.strip() else None
rows=[]
for seed in range(33000,33128):
    tasks,resources=gen(seed); expect=schedule(tasks,resources); rc,actual=canonical(tasks,resources)
    diffs=[]
    if rc!=0 or not actual or not actual.get('ok'): diffs.append('execution')
    else:
        got={s['id']:(s['start_s'],s['end_s']) for s in actual['steps']}
        for tid,s in expect['start'].items():
            if abs(got[tid][0]-s)>1e-9 or abs(got[tid][1]-expect['end'][tid])>1e-9: diffs.append(tid)
        if abs(actual['makespan_s']-expect['makespan_s'])>1e-9: diffs.append('makespan')
    rows.append({'seed':seed,'tasks':len(tasks),'diffs':diffs,'classification':'ACCEPTED' if not diffs else 'UNRESOLVED'})
out={'schema':'poie.s5v-n33-canonical-dag-crosscheck/1','cases':len(rows),'rows':rows,'unresolved':sum(1 for r in rows if r['classification']!='ACCEPTED')}
(R/'audit/phase33/crosscheck.json').write_text(json.dumps(out,indent=2)+'\n'); print(out['cases'],out['unresolved'])
