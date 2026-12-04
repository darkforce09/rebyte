# Subsystem Documentation

**Status:** live

In-depth architectural guides for non-trivial subsystems whose design spans multiple modules or external firewalls:

- [Verification & Equivalence Checking](/documentation/crates/verification/equivalence_checking.md): PE/COFF linking, Unicorn side-by-side VM execution, CodeView call-site checks, coverage seeding, waivers, library matching, and row splitting.
- [Agent Ladder, L0 Generators, and L3 Loop](/documentation/crates/harness/agent_ladder_and_l3.md): Header synthesis, L0 deterministic recognizers, structural clones, L1/L2 escalation ladders, and L3 tool-loop execution.
- [Live Dashboard & Telemetry](/documentation/crates/harness/live_dashboard.md): in-memory unit index built from the log cache, call history from `telemetry.db`, JSON snapshot schema, and `rebyte ui`.
