# ICCR Phase 14 Report — Failure Recovery and Ecosystem Layers

Baseline `7c8a10c6`.

## Failure recovery

Added `fail_equipment` and test
`failed_capability_can_be_restored_by_replacement`:

- failed equipment loses verified capability;
- a replacement/commissioning recipe produces a verified instance;
- capability returns only through that verified instance, never through graph
  reachability.

## Ecosystem transport/repair layers

`EcosystemSpec` now supports:

```text
transport: bool   -> transport-service recipe (parts + energy)
repair: bool      -> repair-machine recipe (spares + energy -> verified machine)
```

Test `transport_and_repair_layers_are_parameterized` verifies resources,
recipes and graph validation.
