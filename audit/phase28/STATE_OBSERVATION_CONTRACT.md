# State Observation Contract

The N28 FMI must expose, from its own native state:

```text
selected robot per task
selected tool per task
robot/tool occupancy intervals
dependency closure lifetime
inventory before/after checkpoint and task completion
applied failure identity/time
task start/completion
restoration state
event sequence/time
```

Missing, malformed or overflowed journal fields fail closed. C harness and fmpy
must read the values independently.
