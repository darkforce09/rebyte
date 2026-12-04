#![forbid(unsafe_code)]
//! `rebyte`: unified command-line entry point for engine reconstruction,
//! equivalence verification, sweep orchestration, and dashboard tooling.

fn main() {
    if let Err(error) = rebyte::cli::run() {
        eprintln!("rebyte: {error}");
        std::process::exit(2);
    }
}
