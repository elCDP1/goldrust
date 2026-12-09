//! Final `hl-rs` binary.
//!
//! H0: only proves that the workspace builds. Real start-up (VFS + assets +
//! engine) arrives in later milestones.

#![deny(unsafe_op_in_unsafe_fn)]

fn main() {
    eprintln!(
        "hl-rs: H0 skeleton. There is no engine or game to start yet.\n\
         See WORKSPACE.md for the real project state."
    );
    std::process::exit(1);
}
