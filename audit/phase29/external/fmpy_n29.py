#!/usr/bin/env python3
import json,subprocess
import numpy as np
from pathlib import Path
from fmpy import simulate_fmu
R=Path(__file__).resolve().parents[3]; D=R/'external/fmu-n28-state'
FMU=str(D/'poie-n28-state.fmu'); H=str(D/'harness')
fields=['selectedTaskBRobot','selectedTaskCRobot','selectedTaskBTool','selectedTaskCTool','dependencyActive','inventoryCheckpoint','inventoryAfterB','inventoryAfterC','inventoryRestoration','appliedFailureId','appliedFailureTime','robotBOccupancyStart','robotBOccupancyEnd','robotCOccupancyStart','robotCOccupancyEnd','toolOccupancyStart','toolOccupancyEnd','dependencyReleaseTime','resourceRejected','taskBStart','taskBEnd','taskCStart','taskCEnd','completedB','completedC','restored','eventKind0','eventKind1','eventKind2','eventKind3','eventKind4','eventKind5','eventKind6','eventKind7','eventTime0','eventTime1','eventTime2','eventTime3','eventTime4','eventTime5','eventTime6','eventTime7']
def run(cf,par,cdur=3600.0,tools=1.0,dep=1.0,inv=100.0):
 dtype=[('time',np.double)]+[(n,np.double) for n in ['t1Duration_s','t2Duration_s','failureTime_s','authorizationValid','proposalRobot','selectedCandidate','taskStartConstraint','taskDuration','continuationFailureTime','continuationFailureTarget','resumeRequest','taskCDuration','parallelTasks','toolsShared','dependencyShared','initialInventory']]
 base=(7200.0,10800.0,9000.0,0.0,2.0,3.0,9000.0,10800.0,cf,1.0,0.0,0.0,par,tools,dep,inv)
 sig=[(0.0,)+base,(9000.0,)+(7200.0,10800.0,9000.0,1.0,2.0,3.0,9000.0,10800.0,cf,1.0,1.0,cdur,par,tools,dep,inv),(25000.0,)+(7200.0,10800.0,9000.0,1.0,2.0,3.0,9000.0,10800.0,cf,1.0,1.0,cdur,par,tools,dep,inv)]
 out=fields+['survived_s']
 res=simulate_fmu(FMU,stop_time=25000.0,step_size=1000.0,output=out,input=np.array(sig,dtype=dtype))
 last={k:float(res[k][-1]) for k in out if k!='survived_s'}; last['survived_s']=float(res['time'][-1]); return last
def main():
 cases={}; ok=True
 for name,args in [('shared',(0.0,0.0,1.0)),('parallel_no_tool',(0.0,1.0,0.0)),('c_interrupted',(21000.0,0.0,1.0)),('prestart',(9500.0,0.0,1.0)),('illegal_parallel_tool',(0.0,1.0,1.0))]:
  cf,par,tools=args; f=run(cf,par,tools=tools)
  cmd=[H,FMU,'x','1','2','7200','10800','9000','3','9000','10800',str(cf),'1','3600',str(par),str(tools),'1','100']
  c=json.loads(subprocess.check_output(cmd,text=True).strip().splitlines()[-1])
  for i in range(8): c[f'eventKind{i}']=c['eventKinds'][i]; c[f'eventTime{i}']=c['eventTimes'][i]
  div=[k for k in fields if abs(f[k]-c[k])>1e-6]
  if name != 'illegal_parallel_tool' and abs(f['survived_s']-c['survived_s'])>1e-6: div.append('survived_s'); cases[name]={'fmpy':f,'harness':{k:c[k] for k in fields+['survived_s']},'divergence':div}; ok &= not div
 out={'schema':'poie.s5v-n28-fmpy/1','cases':cases,'divergence_count':sum(len(v['divergence']) for v in cases.values()),'conforms':ok}
 (Path(__file__).resolve().parent/'fmpy.json').write_text(json.dumps(out,indent=2)+'\n'); print(out['divergence_count'],ok)
if __name__=='__main__': main()
