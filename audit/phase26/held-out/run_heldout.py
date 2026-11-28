#!/usr/bin/env python3
import json,random,subprocess,sys
from pathlib import Path
R=Path(__file__).resolve().parents[3]; H=str(R/'external/fmu-n24-multitask-recovery/harness'); F=str(R/'external/fmu-n24-multitask-recovery/poie-n24-multitask-recovery.fmu')
sys.path.insert(0,str(R/'audit/phase26')); from oracle import expected
def actual(p):
    args=[H,F,'x','1','2','7200',str(p['durations']['B']),'9000','3',str(p['task_start']),str(p['durations']['B']),str(p['failure_time']),'1',str(p['durations']['C']),str(float(p['parallel']))]
    return json.loads(subprocess.check_output(args,text=True).strip().splitlines()[-1])
def main():
    contracts=[]
    for seed in range(4):
        r=random.Random(26000+seed)
        for i in range(16):
            contracts.append({'id':f's{seed}-{i}','seed':seed,'checkpoint':9000.0,'task_start':9000.0,'durations':{'B':10800.0,'C':r.choice([3600.0,10800.0])},'parallel':r.choice([False,True]),'failure_time':r.choice([0.0,9500.0,12000.0,15000.0,21000.0,23400.0]),'horizon':72000.0})
            if i >= 12:
                contracts[-1]['task_start']=10000.0
                contracts[-1]['failure_time']=9500.0
    (R/'audit/phase26/held-out/preregister.json').write_text(json.dumps({'schema':'poie.s5v-n26-heldout-preregister/1','contracts':contracts},indent=2)+'\n')
    rows=[]
    for c in contracts:
        e=expected(c); a=actual(c)
        mism=[]
        for f in ['taskBStart','taskCEnd','completedB','completedC','restored']:
            pass
        checks=[('completedB',1 if e['completedB'] else 0,a['completedB']),('completedC',1 if e['completedC'] else 0,a['completedC']),('restored',1 if e['restored'] else 0,a['restored'])]
        if e['B_started']: checks += [('B_start',e['B']['start'],a['taskBStart']),('B_end',e['B']['end'],a['taskBEnd'])]
        if e['C_started']: checks += [('C_start',e['C']['start'],a['taskCStart']),('C_end',e['C']['end'],a['taskCEnd'])]
        for name,want,got in checks:
            if abs(float(want)-float(got))>1e-6: mism.append({'field':name,'expected':want,'actual':got})
        if e['termination']=='invalidated':
            cls='REJECTED' if a['preStartInvalidated']==1 else 'UNRESOLVED'
        elif mism: cls='UNRESOLVED'
        else: cls='ACCEPTED'
        rows.append({'input':c,'reference_expected':e,'actual':a,'differences':mism,'classification':cls})
    counts={k:sum(1 for x in rows if x['classification']==k) for k in ('ACCEPTED','REJECTED','UNRESOLVED')}
    out={'schema':'poie.s5v-n26-heldout/1','seeds':[26000,26001,26002,26003],'attempted':len(rows),'counts':counts,'cases':rows}
    (R/'audit/phase26/held-out/ledger.json').write_text(json.dumps(out,indent=2)+'\n'); print(counts)
if __name__=='__main__': main()
