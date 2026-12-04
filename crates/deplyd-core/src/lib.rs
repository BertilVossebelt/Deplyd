//! deplyd-core - deciding what deployed, and whether a change is in it.
//!
//! Reaches the outside world only through `deplyd-gateway`, and cannot print:
//! the decide/print split is a boundary the compiler checks, not a convention.

pub use deplyd_gateway as gateway;

pub mod change_lists;
pub mod command_context;
pub mod git;
pub mod github;
pub mod settings;
pub mod targets;
pub mod verdict;
pub mod watching;
pub mod workflows;
