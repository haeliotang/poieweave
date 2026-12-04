#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Independent list-scheduling executor for parameterized DAGs."""
def execute(g):
    by={t.id:t for t in g.tasks}; remaining=set(by); order=sorted(by); started={}; ended={}; inventory=g.inventory
    spans={'robot':[],'tool':[]}; events=[]; now=0.0
    iterations=0
    while remaining:
        iterations+=1
        if iterations>200000: raise ValueError('deadlock')
        ready=[by[i] for i in order if i in remaining and all(r in ended and ended[r]<=now+1e-9 for r in by[i].requires)]
        if not ready:
            future=[ended[r] for r in ended if ended[r]>now+1e-9]
            if not future: raise ValueError('deadlock')
            now=min(future); continue
        progressed=False
        for t in ready:
            s=max([now]+[ended[r] for r in t.requires])
            e=s+t.duration
            def fits(kind,rid):
                if not rid: return True
                cap=g.tool_capacity if kind=='tool' else g.robot_capacity
                overlaps=sum(1 for (other,os_,oe) in spans[kind] if other==rid and os_<e-1e-9 and s<oe-1e-9)
                return overlaps<cap
            if not fits('robot',t.robot) or not fits('tool',t.tool) or t.consumes>inventory+1e-9: continue
            started[t.id]=s; ended[t.id]=e; inventory-=t.consumes; remaining.remove(t.id)
            if t.robot: spans['robot'].append((t.robot,s,e))
            if t.tool: spans['tool'].append((t.tool,s,e))
            events.append(('start',t.id,s)); events.append(('end',t.id,e)); progressed=True
        if not progressed: now+=1.0
    return {'start':started,'end':ended,'inventory':inventory,'events':events,'completed':len(started)==len(g.tasks),'restored':len(started)==len(g.tasks)}
