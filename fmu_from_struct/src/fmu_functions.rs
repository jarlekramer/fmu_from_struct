//! The functions that the user implements for the struct, and the types they return.

use crate::InitializationContext;

/// The error type returned by the functions in `FmuFunctions`. Any error type can be converted to
/// it, so the `?` operator works with, e.g., `std::io::Error`, and a string can be used as an error
/// with `Err("message".into())`.
///
/// An error makes the FMI function return `Error`, which means that the simulation can not
/// continue. The message, followed by the messages of the errors in its source chain, is sent to
/// the importer through the logger callback, if the importer has turned logging on.
pub type FmuError = Box<dyn std::error::Error + Send + Sync>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// The outcome of a successful call to `FmuFunctions::do_step`.
pub enum StepOutcome {
    /// The step was completed, and the simulation can continue.
    Continue,
    /// The step was completed, but the model asks the importer to stop the simulation, e.g.,
    /// because a end condition is reached. The values at the end of the step are still valid.
    /// Further steps are not allowed, and give an error.
    ///
    /// In FMI 3, this sets `terminateSimulation` in `fmi3DoStep`. In FMI 2, `fmi2DoStep` returns
    /// `fmi2Discard`, and `fmi2GetBooleanStatus(fmi2Terminated)` returns true, as described in the
    /// standard.
    Terminate,
}

/// Functions that must be implemented for any struct that uses this derive macro. The only required
/// one is the `do_step`. The `exit_initialization_mode` has default behavior.
pub trait FmuFunctions {
    /// Steps the simulation forward in time, from `current_time` to `current_time + time_step`.
    /// Necessary for all models.
    ///
    /// Returns `Ok(StepOutcome::Continue)` if the step was successful, or
    /// `Ok(StepOutcome::Terminate)` to ask the importer to stop the simulation after this step.
    /// An error means that the step failed, and the simulation can not continue.
    fn do_step(&mut self, current_time: f64, time_step: f64) -> Result<StepOutcome, FmuError>;

    /// Can be used to set internal (private) variables based on parameters from the model
    /// description file. It Does nothing by default. Can be overridden if some custom
    /// initialization behavior is needed.
    ///
    /// The information from the importer is passed in the `context`: the experiment setup (start
    /// time, and optionally stop time and tolerance) and information about the instance (name and
    /// resource path). It is only available here, so models that need it later must store a copy
    /// in their own fields.
    ///
    /// An error means that the model can not be initialized, e.g., because of invalid parameters
    /// or a time interval that the model is not valid for, and the simulation can not start.
    fn exit_initialization_mode(&mut self, _context: &InitializationContext) -> Result<(), FmuError> {
        Ok(())
    }
}
