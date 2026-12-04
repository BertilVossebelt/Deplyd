//! `deplyd status pr` and `deplyd status commit`, which share one path.

pub(crate) mod command;
pub(crate) mod print;

pub(crate) use command::*;
