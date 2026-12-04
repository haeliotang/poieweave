#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
import json,sys
from pathlib import Path
sys.path.insert(0,str(Path(__file__).resolve().parent))
from model import Task,Graph,run,validate,CycleError
from properties import check
R=Path(__file__).resolve().parents[3]
def t(i,d,robot=None,tool=None,req=(),cons=0): return Task(i,d,robot,tool,req,cons)
scenarios={
 'serial':Graph([t('a',1,'r1'),t('b',1,'r1',req=('a',)),t('c',1,'r1',req=('b',))]),
 'parallel':Graph([t('a',1,'r1'),t('b',1,'r2')]),
 'fork_join':Graph([t('a',1,'r3'),t('b',2,'r1',req=('a',)),t('c',3,'r2',req=('a',)),t('d',1,'r3',req=('b','c'))]),
 'multilevel':Graph([t(f'n{i}',1,f'r{i%3}',req=(f'n{i-1}',) if i else ()) for i in range(6)]),
 'shared_tool':Graph([t('a',2,'r1','tool1'),t('b',2,'r2','tool1')]),
}
results={}
for name,g in scenarios.items():
 tr=run(g); p=check(g,tr); results[name]={'completed':tr['completed'],'problems':p,'accepted':not p,'events':tr['events']}
cycle_rejected=False
try: validate(Graph([t('a',1,req=('b',)),t('b',1,req=('a',))]))
except CycleError: cycle_rejected=True
results['cycle_rejection']={'cycle_rejected':cycle_rejected}
out={'schema':'poie.s5v-n31-dag-properties/1','results':results,'all_accepted':all(v.get('accepted',True) for k,v in results.items())}
(R/'audit/phase31/dag/properties.json').write_text(json.dumps(out,indent=2)+'\n'); print(out['all_accepted'],results['cycle_rejection'])
if __name__=='__main__': pass
