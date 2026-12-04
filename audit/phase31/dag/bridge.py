#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Bridge bounded N29/FMI cases into the parameterized DAG resource model."""
import json,sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parent))
from model import Task,Graph,run,validate
from properties import check
R=Path(__file__).resolve().parents[3]
rows=[]; mismatches=[]
for r in json.loads((R/'audit/phase29/held-out/ledger.json').read_text())['rows']:
    i=r['input']; a=r['actual']
    if i['parallel'] and i['tools']:
        rows.append({'id':i['id'],'diffs':[],'classification':'REJECTED','reason':'parallel shared exclusive tool'}); continue
    deps=() if i['parallel'] else ('B',)
    g=Graph([Task('B',i['durations']['B'],'robot-m3','tool-t1' if i['tools'] else None),
             Task('C',i['durations']['C'],'robot-m2','tool-t1' if i['tools'] else None,requires=deps)],
            inventory=i['inventory'])
    tr=run(g)
    off=i['task_start']; starts={k:v+off for k,v in tr['start'].items()}; ends={k:v+off for k,v in tr['end'].items()}
    fail=i['failure_time']
    first=min(starts.values()) if starts else 0
    prestart=fail>0 and fail<first
    if fail>0:
        starts={k:v for k,v in starts.items() if v<=fail}
        ends={k:v for k,v in ends.items() if k in starts}
    completedB=bool('B' in starts and (fail==0 or ends['B']<=fail))
    completedC=bool('C' in starts and (fail==0 or ends['C']<=fail))
    if prestart: completedB=completedC=False
    restored=completedB and completedC
    row={'id':i['id'],'tasks':2,'start':starts,'end':ends,'prestart':prestart,'completedB':completedB,'completedC':completedC,'restored':restored,'inventory':tr['inventory'],'problems':check(g,tr)}
    expected={'start':{'B':a['taskBStart'],'C':a['taskCStart']},'end':{'B':a['taskBEnd'],'C':a['taskCEnd']},'prestart':bool(a['preStartInvalidated']),'completedB':bool(a['completedB']),'completedC':bool(a['completedC']),'restored':bool(a['restored'])}
    diffs=[]
    for k in ('prestart','completedB','completedC','restored'):
        if row[k]!=expected[k]: diffs.append(k)
    for tid in ('B','C'):
        if row['start'].get(tid,0)!=expected['start'][tid] or row['end'].get(tid,0)!=expected['end'][tid]: diffs.append(f'{tid}_time')
    rows.append({'id':i['id'],'diffs':diffs,'classification':'ACCEPTED' if not diffs and not row['problems'] else 'UNRESOLVED'})
    if diffs or row['problems']: mismatches.append((i['id'],diffs,row['problems']))
out={'schema':'poie.s5v-n31-bounded-bridge/1','cases':len(rows),'rows':rows,'unresolved':sum(1 for x in rows if x['classification']=='UNRESOLVED'),'mismatches':mismatches[:5]}
(R/'audit/phase31/held-out/bounded-bridge.json').write_text(json.dumps(out,indent=2)+'\n'); print(out['cases'],out['unresolved'],mismatches[:2])
