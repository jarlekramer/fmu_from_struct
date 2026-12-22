//! The experiment setup that the importer gives at the start of every simulation run.

#[derive(Debug, Default, Clone, Copy, PartialEq)]
/// The experiment setup given by the importer at the start of every simulation run. It is passed to
/// `FmuFunctions::exit_initialization_mode` as part of the `InitializationContext`.
///
/// In FMI 2, the values come from `fmi2SetupExperiment`, and in FMI 3 from the arguments to
/// `fmi3EnterInitializationMode`. The FMU itself makes sure that the simulation starts at
/// `start_time` and does not go past `stop_time`, so the values are only needed by models that
/// want to use them, e.g., to check that the model is valid in the time interval, to allocate
/// memory, or to set the tolerance of an internal solver.
pub struct ExperimentSetup {
    /// The start time of the simulation. The first call to `do_step` starts at this time.
    pub start_time: f64,
    /// The stop time of the simulation, if defined by the importer. The FMU returns an error if
    /// the importer tries to step past it.
    pub stop_time: Option<f64>,
    /// The tolerance for internal solvers, if defined by the importer. The standard suggests to
    /// use it as the relative tolerance for the error estimation in an internal integrator, but
    /// it may be ignored.
    pub tolerance: Option<f64>,
}

impl ExperimentSetup {
    #[doc(hidden)]
    /// Creates the experiment setup from the arguments that the importer gives to
    /// `fmi2SetupExperiment` / `fmi3EnterInitializationMode`, where the stop time and tolerance
    /// are only valid if the corresponding `defined` flag is true.
    pub fn from_fmi_arguments(
        tolerance_defined: bool,
        tolerance: f64,
        start_time: f64,
        stop_time_defined: bool,
        stop_time: f64,
    ) -> Self {
        Self {
            start_time,
            stop_time: if stop_time_defined { Some(stop_time) } else { None },
            tolerance: if tolerance_defined { Some(tolerance) } else { None },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn experiment_from_fmi_arguments() {
        assert_eq!(
            ExperimentSetup::from_fmi_arguments(false, 1e-3, 2.0, false, 10.0),
            ExperimentSetup { start_time: 2.0, stop_time: None, tolerance: None }
        );
        assert_eq!(
            ExperimentSetup::from_fmi_arguments(true, 1e-3, 2.0, true, 10.0),
            ExperimentSetup { start_time: 2.0, stop_time: Some(10.0), tolerance: Some(1e-3) }
        );
    }
}
