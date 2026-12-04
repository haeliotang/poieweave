#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
from model import State,Machine,capability,repair,build,produce
def run(seed, policy='expand', steps=20):
    s=State([Machine('m0',1.0,1.0)],parts=4.0,energy=40.0)
    ip,ie=s.parts,s.energy
    for _ in range(steps):
        worst=min((m for m in s.machines),key=lambda m:m.health)
        if policy in ('repair','expand') and worst.health<0.5 and s.parts>=2 and s.energy>=1:
            repair(s,worst.id)
        elif policy=='expand' and s.parts>=5 and s.energy>=3 and capability(s)>0:
            build(s)
        else:
            produce(s)
    return s,ip,ie
