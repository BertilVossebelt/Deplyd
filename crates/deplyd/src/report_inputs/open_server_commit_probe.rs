//! Opening the probe that asks a server which commit it runs.

use crate::report_inputs::test_stubs;
use crate::terminal;
use deplyd_core::gateway::request_version_endpoint::{Probe, ReadOnlyProbe};

/// Where version endpoints are asked: files when GitHub is stubbed, the network
/// otherwise.
pub(crate) fn open_probe() -> Box<dyn Probe> {
    if let Some(files) = test_stubs::FileProbe::from_environment() {
        return Box::new(files);
    }
    match ReadOnlyProbe::new() {
        Ok(probe) => Box::new(probe),
        Err(error) => terminal::stop(&error, &[]),
    }
}
