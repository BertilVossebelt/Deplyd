//! Labels: the short name a target reports under, read from a job or a deployment.

/// Carry no information. Stripped whole: as substrings they leave "build-and".
const LABEL_NOISE: &[&str] = &[
    "deploy",
    "deploys",
    "deployment",
    "deploying",
    "quick",
    "to",
    "and",
    "the",
    "job",
];

/// A job's name becomes its label, so `deploy-api` reports as `API`.
pub fn target_label(job_name: &str) -> String {
    let last = job_name.rsplit('/').next().unwrap_or(job_name).trim();

    // A matrix leg arrives as "deploy (api, eu-west-1)", and those values are what
    // tell the legs apart, so they belong in the label.
    let (name, values) = match (last.find('('), last.ends_with(')')) {
        (Some(open), true) => (&last[..open], &last[open + 1..last.len() - 1]),
        _ => (last, ""),
    };

    let parts: Vec<String> = [clean_label_part(name), clean_label_part(values)]
        .into_iter()
        .filter(|piece| !piece.is_empty())
        .collect();

    if parts.is_empty() {
        // An empty label matches every workflow when concerns are worked out.
        if last.trim().is_empty() {
            return "DEPLOY".to_string();
        }
        return last.to_uppercase();
    }
    parts.join("-").to_uppercase()
}

fn clean_label_part(text: &str) -> String {
    text.split(|c: char| c.is_whitespace() || c == '_' || c == ',' || c == '-')
        .filter(|segment| !segment.is_empty())
        .filter(|segment| !LABEL_NOISE.contains(&segment.to_lowercase().as_str()))
        .collect::<Vec<_>>()
        .join("-")
}

/// The label of a deployment's environment: "Production – opg-shop" is OPG-SHOP,
/// the part that names what was deployed. A name without such a part is the label.
pub fn deployment_label(environment: &str) -> String {
    let (_, project) = crate::command_context::split_deployment_environment(environment);
    target_label(project)
}

#[cfg(test)]
#[path = "name_targets_tests.rs"]
mod deployment_label_tests;
