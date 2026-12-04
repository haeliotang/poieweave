# Canonical DAG Contract

`ExplicitRepairTask.requires` names predecessor task ids. The scheduler may
start a task only after every predecessor has an end time; unknown ids and
forward/cyclic references are rejected before execution. Empty `requires`
preserves all legacy behavior.
