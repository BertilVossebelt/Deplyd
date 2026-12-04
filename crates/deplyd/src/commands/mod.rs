//! One folder or file per command, named as you type it.

pub(crate) mod check;
pub(crate) mod completions;
pub(crate) mod config;
pub(crate) mod hooks;
pub(crate) mod list;
pub(crate) mod quota;
pub(crate) mod remember;
pub(crate) mod status;
pub(crate) mod uninstall;
pub(crate) mod update;
pub(crate) mod watch;

pub(crate) use check::*;
pub(crate) use quota::*;
pub(crate) use remember::*;
pub(crate) use uninstall::*;
pub(crate) use update::*;
