//! What to say when the command line was typed wrong.

use super::help;
use crate::commands::completions;
use crate::terminal;
use std::process::ExitCode;

/// A command line that could not be read. clap answers a typo with a usage
/// block and a missing subcommand with the whole help page, so this says what
/// was not understood and leaves the rest to `--help`.
pub(crate) fn explain_typing_mistake(error: clap::Error) -> ExitCode {
    use clap::error::{ContextKind, ContextValue, ErrorKind};

    if let Some(code) = help::show_help_or_version(&error) {
        return code;
    }

    let one = |kind| match error.get(kind) {
        Some(ContextValue::String(value)) => Some(value.clone()),
        _ => None,
    };
    let many = |kind| match error.get(kind) {
        Some(ContextValue::Strings(values)) => values.clone(),
        _ => Vec::new(),
    };

    let mut hints: Vec<String> = Vec::new();
    // Which verb the mistake was under, so --help can point at that one.
    let mut verb = "deplyd".to_string();

    let said = match error.kind() {
        ErrorKind::InvalidSubcommand => {
            let what = one(ContextKind::InvalidSubcommand).unwrap_or_else(|| "that".into());
            for near in many(ContextKind::SuggestedSubcommand) {
                hints.push(format!("Did you mean {}?", near.trim_matches('\'')));
            }
            format!("deplyd has no '{what}' command.")
        }
        ErrorKind::UnknownArgument => {
            let what = one(ContextKind::InvalidArg).unwrap_or_else(|| "that".into());
            for near in many(ContextKind::SuggestedArg) {
                hints.push(format!("Did you mean {}?", near.trim_matches('\'')));
            }
            format!("'{what}' is not one of this command's options.")
        }
        ErrorKind::MissingSubcommand => {
            // clap names the path as it was invoked, e.g. "deplyd.exe list".
            let path = one(ContextKind::InvalidSubcommand).unwrap_or_default();
            let mut words = path.split_whitespace().skip(1).peekable();
            let nested = words.peek().is_some();

            // Asked of the tree, not the error: clap's list counts `complete`,
            // which is hidden because the shell calls it and people do not.
            let choices = completions::visible_children(words);
            if !choices.is_empty() {
                hints.push(choices.join(", "));
            }

            if nested {
                verb = path.replace(".exe", "");
                format!("{verb} needs to know which one.")
            } else {
                "deplyd needs to know what to do.".to_string()
            }
        }
        // Everything else is about a value, and clap's own first line already
        // names it better than a guess from the kind would.
        _ => clap_first_line(&error),
    };

    hints.push(format!("Run {verb} --help to see what it takes."));
    terminal::refuse(&said, &hints);
    // 2 is what a shell expects of a usage error, and is not one of the verdicts.
    ExitCode::from(2)
}

/// clap's own first line, without its "error: " prefix or the usage block under it.
fn clap_first_line(error: &clap::Error) -> String {
    let rendered = error.render().to_string();
    let first = rendered
        .lines()
        .find(|line| !line.trim().is_empty())
        .unwrap_or_default();
    first
        .trim()
        .strip_prefix("error: ")
        .unwrap_or(first.trim())
        .to_string()
}
