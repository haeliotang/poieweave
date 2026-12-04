#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 Inceptless <support@inceptless.com>
# SPDX-License-Identifier: AGPL-3.0-or-later
"""Independent property checker for DAG traces (no use of model internals)."""
def check(g, trace):
    problems=[]
    by={t.id:t for t in g.tasks}
    for t in g.tasks:
        if t.id in trace['start']:
            for r in t.requires:
                if r not in trace['end'] or trace['end'][r] > trace['start'][t.id]+1e-9:
                    problems.append(('dependency',t.id,r))
    spans=[(t.robot,t.id,trace['start'][t.id],trace['end'][t.id]) for t in g.tasks if t.id in trace['start'] and t.robot]
    for i in range(len(spans)):
        for j in range(i+1,len(spans)):
            if spans[i][0]==spans[j][0] and spans[i][2] < spans[j][3]-1e-9 and spans[j][2] < spans[i][3]-1e-9:
                problems.append(('robot_exclusivity',spans[i][1],spans[j][1]))
    consumed=sum(t.consumes for t in g.tasks if t.id in trace['start'])
    if abs((g.inventory-consumed)-trace['inventory'])>1e-6: problems.append(('inventory_conservation',g.inventory-consumed,trace['inventory']))
    if trace['completed'] and not trace['restored']: problems.append(('restoration',))
    return problems
