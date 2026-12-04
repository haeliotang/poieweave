#!/usr/bin/env python3
"""Independent resource-causal expected outcome."""
def expected(c):
    b0=c['task_start']; bdur=c['durations']['B']; cdur=c['durations']['C']; par=c['parallel']; tools=c['tools']
    illegal=par and tools
    b={'start':b0,'end':b0+bdur}; cs=b0 if par else b['end']; ce=cs+cdur
    inv=c['inventory']; fail=c['failure_time']
    if illegal:
        return {'legal':False,'termination':'rejected','resourceRejected':True,'B':b,'C':{'start':cs,'end':ce}}
    b_started=fail==0 or fail>=b0; c_started=fail==0 or fail>=cs
    if fail and fail<b0:
        return {'legal':True,'termination':'invalidated','invalidated':True,'B':b,'C':{'start':cs,'end':ce},'b_started':False,'c_started':False,'completedB':False,'completedC':False,'restored':False,'inventory':inv}
    completedB=fail==0 or fail>=b['end']; completedC=fail==0 or fail>=ce
    restored=completedB and completedC
    invB=inv-10 if b_started else inv; invC=invB-5 if c_started else invB
    return {'legal':True,'termination':'completed' if restored else 'blocked','B':b,'C':{'start':cs,'end':ce},'b_started':b_started,'c_started':c_started,'completedB':completedB,'completedC':completedC,'restored':restored,'inventory':inv,'inventoryAfterB':invB,'inventoryAfterC':invC,'inventoryRestoration':invC if restored else 0,'dependencyReleaseTime':max(b['end'],ce) if restored else 0,'dependencyActive':0 if restored else 1,'appliedFailureId':1 if fail and fail<max(b['end'],ce) else 0,'appliedFailureTime':fail if fail and fail<max(b['end'],ce) else 0,'survived':max(b['end'],ce) if restored else (fail if fail else max(b['end'],ce))}
