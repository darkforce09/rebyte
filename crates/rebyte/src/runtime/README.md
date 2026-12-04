# runtime

Process-wide concurrency and safety infrastructure shared across all `rebyte` engines and systems.

## Modules

- **slot_scheduler/**: Fair FIFO/weighted permits for MSVC compilation and Unicorn emulation, the per-quota-group cap on model calls in flight (`max_concurrent`), memory-pressure gating, and live activity tracking for the daemon and dashboard.
- **worker_pool/**: Bounded thread-pool mapper (`resilient_map`) that isolates worker panics and retries once before marking a work unit failed.
- **quota_outage/**: In-memory quota-group outage latch and consecutive failure counters tripped by repeated failed calls and cleared by `rebyte pools clear <group>`.
- **git/**: Shared scoped `git` status, staging, `--only` commit, and push helpers used by `claims/` and `model_loop/`.
- **test_support/**: Unit-test-only (`#[cfg(test)]`) fixtures for spinning up temporary operation logs and project configs.
