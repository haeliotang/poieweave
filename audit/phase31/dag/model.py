#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Parameterized DAG execution model with resource lifecycle semantics."""
from dataclasses import dataclass,field

@dataclass
class Task:
    id:str; duration:float; robot:str|None=None; tool:str|None=None
    requires:tuple[str,...]=(); consumes:float=0.0; restores:bool=False

@dataclass
class Graph:
    tasks:list[Task]; inventory:float=100.0; tool_capacity:int=1; robot_capacity:int=1

class CycleError(ValueError): pass

def validate(g:Graph):
    ids={t.id for t in g.tasks}
    if len(ids)!=len(g.tasks): raise ValueError('duplicate task id')
    for t in g.tasks:
        if any(r not in ids for r in t.requires): raise ValueError('unknown dependency')
    state={}; order=[]
    def visit(n):
        if state.get(n)==1: raise CycleError(f'cycle at {n}')
        if state.get(n)==2: return
        state[n]=1
        for r in next(t for t in g.tasks if t.id==n).requires: visit(r)
        state[n]=2; order.append(n)
    for n in sorted(ids): visit(n)
    return order

def run(g:Graph, fail:str|None=None, fail_at:float|None=None, max_time:float=1e9):
    validate(g)
    end={}; start={}; occupied=[]; inventory=g.inventory; events=[]; now=0.0
    def ready(t): return all(r in end and end[r] <= now+1e-9 for r in t.requires)
    def free(t):
        s=now; e=now+t.duration
        for (rid,rs,re,tid) in occupied:
            if (t.robot and rid==t.robot) or (t.tool and rid==t.tool):
                if rs < e-1e-9 and s < re-1e-9: return False
        return True
    while len(start)<len(g.tasks):
        if now>max_time: raise ValueError('horizon exceeded')
        candidates=[t for t in g.tasks if t.id not in start and ready(t)]
        progressed=False
        for t in candidates:
            if t.id==fail and fail_at is not None:
                start[t.id]=fail_at; end[t.id]=fail_at; events.append(('failure',t.id,fail_at)); progressed=True; continue
            if not free(t) or t.consumes>inventory+1e-9: continue
            start[t.id]=now; end[t.id]=now+t.duration; inventory-=t.consumes
            for rid in (t.robot,t.tool):
                if rid: occupied.append((rid,start[t.id],end[t.id],t.id))
            events.append(('start',t.id,start[t.id])); events.append(('end',t.id,end[t.id])); progressed=True
        if progressed: now+=1.0; continue
        running=[e for e in end.values() if e>now+1e-9]
        if running: now=min(running); continue
        raise ValueError(f'deadlock at {now}')
    return {'start':start,'end':end,'inventory':inventory,'events':events,'completed':len(end)==len(g.tasks),'restored':len(end)==len(g.tasks)}
