//! The command line: what you can type, and reading what was typed.

pub(crate) mod argument_values;
pub(crate) mod background_arguments;
pub(crate) mod change_to_check;
pub(crate) mod commands_and_options;
pub(crate) mod help;
#[cfg(test)]
#[path = "command_line_tests.rs"]
mod tests;
pub(crate) mod typed_wrong;

pub(crate) use argument_values::*;
pub(crate) use background_arguments::*;
pub(crate) use change_to_check::*;
pub(crate) use commands_and_options::*;
pub(crate) use typed_wrong::*;
