#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Bounded-observation maintenance: interval health estimates drive repair."""
from dataclasses import dataclass,field

@dataclass
class Machine:
    id:str; capability:float; health:float

@dataclass
class State:
    machines:list; parts:float; energy:float; produced:float=0.0; consumed_parts:float=0.0; consumed_energy:float=0.0; built:int=0; repairs:int=0

def capability(s): return sum(m.capability*m.health for m in s.machines)

def observe(m, seed, step):
    import random
    r=random.Random(seed*1000+step)
    error=r.uniform(-0.15,0.15)
    return max(0.0,min(1.0,m.health+error))

def run(seed, policy='interval', steps=24, obs_error=0.15):
    import random
    r=random.Random(seed)
    s=State([Machine('m0',1.0,1.0),Machine('m1',1.0,1.0)],parts=8.0,energy=80.0)
    for step in range(steps):
        obs={m.id:(observe(m,seed,step) if policy=='interval' else m.health) for m in s.machines}
        worst=min(s.machines,key=lambda m:(obs[m.id] if policy!='oracle' else m.health))
        estimate=obs[worst.id] if policy!='oracle' else worst.health
        if estimate<0.55 and s.parts>=2 and s.energy>=1:
            worst.health=1.0; s.parts-=2; s.consumed_parts+=2; s.energy-=1; s.consumed_energy+=1; s.repairs+=1
        elif s.parts>=5 and s.energy>=3 and capability(s)>0:
            s.machines.append(Machine(f'm{len(s.machines)}',1.0,1.0)); s.parts-=5; s.consumed_parts+=5; s.energy-=3; s.consumed_energy+=3; s.built+=1
        else:
            cap=capability(s); e=min(s.energy,cap*0.5); cap=cap if e>0 else 0
            if e>=cap*0.5:
                s.energy-=e; s.consumed_energy+=e; s.parts+=cap*0.5; s.produced+=cap*0.5
            for m in s.machines: m.health=max(0.0,m.health-r.uniform(0.05,0.15))
    return s
