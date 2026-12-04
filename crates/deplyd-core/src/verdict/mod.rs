//! What deplyd concluded, as data. Printed or serialised from the same object, so
//! a script and a person cannot be told different things.

mod find_change_in_deploy;
mod json_documents;
mod judge_change;
mod judge_target;
mod verdict_data;

use find_change_in_deploy::*;
pub use json_documents::*;
pub use judge_change::*;
use judge_target::*;
pub use verdict_data::*;

#[cfg(test)]
#[path = "verdict_tests.rs"]
mod tests;
