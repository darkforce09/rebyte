# Runbooks

**Status:** live

Step-by-step operational procedures for setting up a workstation, running daily area reconstruction, executing phased size-band sweeps, and running verification and repository checks:

- [Workstation Setup](/documentation/runbooks/workstation_setup.md): Prerequisites, binary builds, `rebyte setup`, Windows SDK headers, and git hooks.
- [Daily Reconstruction](/documentation/runbooks/daily_reconstruction.md): Area claims, isolated worktrees, `rebyte run`, `rebyte verify`, `rebyte split`, `rebyte waive`, and merge workflow.
- [Phased Sweeps](/documentation/runbooks/phased_sweeps.md): Track P1/P2 size bands, `rebyte sweep`, `rebyte ui`, `rebyte watch`, and unattended stop/resume controls.
- [Peer Sync: Two-Machine Setup and Test](/documentation/runbooks/peer_sync_two_machines.md): The relay on a member's own computer, inviting and joining a member, and confirming both machines hold the same data.
- [Testing and CI](/documentation/runbooks/testing_and_ci.md): Running `cargo xtask check all`, throttled local verification, and inspecting static repository laws.
