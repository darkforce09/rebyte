# domain

Typed domain models shared across verification, model harness, claims, status, and UI code:

- **`units/`**: `UnitFile` and typed `UnitFunction` (`FunctionState` + `Vec<u64>` waivers), area classification, roadmap claim lookup, and loading from the `rebyte.db` cache of the log.
- **`source_sections/`**: Zero-copy and owned parsers for `// ---- 0x<hex>` function sections in reconstructed `.cpp` files.
- **`source_hash/`**: SHA-256 of a function's `.cpp` plus the project headers it includes; the operation log keys verdicts by it (definition in `rebyte_storage/src/oplog/README.md`).
