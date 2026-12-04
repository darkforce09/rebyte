# pattern_generator

Model-free deterministic C++ code writers that settle repetitive engine functions at zero token cost before escalating to language models (`rebyte generate` and pre-ladder hooks).

## Structure

- **patterns/**: Fixed machine-code recognisers grouped into `simple/` (thunks, accessors, plain/copy/ref-counted constructors, RTTI chains, singletons, pointer dispatch), `composite_ctor/`, `composite_dtor/`, and `scalar_deleting_dtor/`.
- **clones/**: Structural skeleton extraction, verified-function index, ranking, literal/symbol rewriting, and instantiation (`clone-t1`/`clone-t2`).
- **runner/**: Single-function pre-ladder hook (`single_function.rs`), bulk area sweep (`bulk_run.rs`), isolated compile probes (`compile_isolation.rs`), decoded instruction view (`decoded_insn.rs`), C++ block rendering (`render_block.rs`), and unit header helpers (`unit_files.rs`).
- **tests/**: Unit tests for end-to-end pattern generation and block rendering.
