#!/usr/bin/env python3
"""Independent expected-outcome oracle. Computes expectation from the contract only."""
def expected(contract):
    c=contract; b0=c.get('task_start',c['checkpoint']); bdur=c['durations']['B']; cdur=c['durations']['C']; par=c['parallel']
    b_start=b0; b_end=b_start+bdur
    c_start=b0 if par else b_end; c_end=c_start+cdur
    fail=c.get('failure_time') or 0.0
    exp={'B':{'start':b_start,'end':b_end},'C':{'start':c_start,'end':c_end},'B_started':True,'C_started':True,
         'completedB':True,'completedC':True,'restored':True,'termination':'completed','invalidated':False}
    if fail and fail < b_start:
        exp.update(completedB=False,completedC=False,restored=False,termination='invalidated',invalidated=True)
    elif fail and fail < max(b_end,c_end):
        exp['B_started']=fail >= b_start
        exp['C_started']=fail >= c_start
        exp['completedB']=fail >= b_end
        exp['completedC']=fail >= c_end
        exp['restored']=exp['completedB'] and exp['completedC']
        exp['termination']='blocked'
    horizon=c.get('horizon')
    if horizon is not None and max(b_end,c_end) > horizon:
        exp.update(restored=False,termination='horizon')
    return exp
