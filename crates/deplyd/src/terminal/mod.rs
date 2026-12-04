//! Everything about the terminal: colours, text width, links, report rows, and
//! stopping with a message.

pub(crate) mod colours_and_glyphs;
pub(crate) mod json_output;
pub(crate) mod links;
pub(crate) mod progress_notes;
pub(crate) mod report_rows;
pub(crate) mod stop_and_refuse;
pub(crate) mod text_width;

pub(crate) use colours_and_glyphs::*;
pub(crate) use json_output::*;
pub(crate) use links::*;
pub(crate) use progress_notes::*;
pub(crate) use report_rows::*;
pub(crate) use stop_and_refuse::*;
pub(crate) use text_width::*;

#[cfg(test)]
#[path = "terminal_tests.rs"]
mod tests;
