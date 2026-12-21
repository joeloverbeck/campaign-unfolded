//! The tool `scripts/mutate` runs: unfolded-tabletop's `plant-fault`, at the revision this
//! workspace pins. It is an example so that it builds from the table's development
//! dependencies alone, and the table's own packages take nothing from it.

use std::process::ExitCode;

fn main() -> ExitCode {
    ExitCode::from(unfolded_dev_tools::planted_fault::run_from(
        std::env::args_os(),
    ))
}
