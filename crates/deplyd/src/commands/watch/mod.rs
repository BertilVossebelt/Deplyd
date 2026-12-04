//! `deplyd watch`, and managing the watchers it starts.

pub(crate) mod default;
pub(crate) mod log;
pub(crate) mod restart;
pub(crate) mod route_watcher_actions;
pub(crate) mod start;
pub(crate) mod startup;
pub(crate) mod stop;

pub(crate) use route_watcher_actions::*;
pub(crate) use start::*;
pub(crate) use startup::*;
