//! `deplyd status`, and its `pr`, `commit` and `run` subcommands.

pub(crate) mod default;
pub(crate) mod print_target_blocks;
pub(crate) mod run;
pub(crate) mod verdict;

pub(crate) use print_target_blocks::*;
