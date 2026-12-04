# Resource Causal Contract

```text
RESOURCE_EXCLUSIVITY  robot/tool intervals may not overlap for the same resource
TOOL_CAPACITY         one exclusive tool cannot be held by B and C simultaneously
ROBOT_OWNERSHIP       a task's selected robot is exclusive for its interval
DEPENDENCY_LIFETIME   shared dependency released only after last user exits
INVENTORY_CONSERVATION consumption only for tasks actually executed
FAILURE_CONTINUITY    applied failures remain visible
ATOMIC_RESTORATION    restoration only after all tasks complete
```

`parallel=true` with `tools=true` is illegal and must be rejected. `tools=false`
means no tool, not two independent tools.
