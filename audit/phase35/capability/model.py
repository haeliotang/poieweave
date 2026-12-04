#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Recursive production / self-repair / net-capacity accounting model."""
from dataclasses import dataclass,field

@dataclass
class Machine:
    id:str; capability:float; health:float=1.0

@dataclass
class State:
    machines:list; parts:float; energy:float; time:float=0.0
    produced_parts:float=0.0; consumed_parts:float=0.0; consumed_energy:float=0.0; built:int=0; repairs:int=0
    ledger:list=field(default_factory=list)

def capability(s): return sum(m.capability*m.health for m in s.machines)
def degrade(s): 
    for m in s.machines:
        used=0.2*min(1.0,m.health)
        m.health=max(0.0,m.health-used)

def produce(s, hours=1.0, energy_per_cap=0.5):
    cap=capability(s); energy=cap*hours*energy_per_cap
    if energy>s.energy+1e-9: return False
    s.energy-=energy; s.consumed_energy+=energy
    parts=cap*hours; s.parts+=parts; s.produced_parts+=parts
    s.time+=hours; degrade(s); return True

def repair(s, machine_id, parts_cost=2.0, energy_cost=1.0):
    m=next((x for x in s.machines if x.id==machine_id),None)
    if m is None or s.parts<parts_cost or s.energy<energy_cost: return False
    s.parts-=parts_cost; s.consumed_parts+=parts_cost; s.energy-=energy_cost; s.consumed_energy+=energy_cost
    m.health=1.0; s.repairs+=1; s.time+=0.5; return True

def build(s, capability_per_machine=1.0, parts_cost=5.0, energy_cost=3.0):
    if s.parts<parts_cost or s.energy<energy_cost or capability(s)<=0: return False
    s.parts-=parts_cost; s.consumed_parts+=parts_cost; s.energy-=energy_cost; s.consumed_energy+=energy_cost
    s.machines.append(Machine(f"m{len(s.machines)}",capability_per_machine)); s.built+=1; s.time+=1.0; return True

def invariants(initial_parts, initial_energy, s):
    p=[]
    if abs((initial_parts+s.produced_parts-s.consumed_parts)-s.parts)>1e-6: p.append(('parts_conservation',initial_parts+s.produced_parts-s.consumed_parts,s.parts))
    if abs((initial_energy-s.consumed_energy)-s.energy)>1e-6: p.append(('energy_conservation',initial_energy-s.consumed_energy,s.energy))
    if s.parts<-1e-9 or s.energy<-1e-9: p.append(('negative_inventory',s.parts,s.energy))
    if len(s.machines)!=1+s.built: p.append(('machine_accounting',len(s.machines),s.built))
    if capability(s)<0: p.append(('negative_capacity',capability(s)))
    if any(m.health<0 or m.health>1 for m in s.machines): p.append(('health_range',))
    if s.consumed_parts+1e-9 < 5.0*s.built+2.0*s.repairs: p.append(('build_repair_cost',s.consumed_parts,s.built,s.repairs))
    if s.consumed_energy+1e-9 < 3.0*s.built+1.0*s.repairs: p.append(('energy_cost',s.consumed_energy,s.built,s.repairs))
    return p
