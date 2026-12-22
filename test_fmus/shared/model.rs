//! The model used to test the generated FMI functions. It is shared by the `fmi2` and `fmi3` test
//! crates, which select the FMI version with a cargo feature.
//!
//! The parameters decide how the model behaves, so that the tests can trigger termination
//! requests, errors and panics. The outputs show what the model has seen, e.g., the experiment
//! setup, the instance information and the time of the last step.

use fmu_from_struct::prelude::*;

#[derive(Fmu)]
#[cfg_attr(feature = "fmi2", fmu_from_struct(fmi_version = 2))]
#[cfg_attr(feature = "fmi3", fmu_from_struct(fmi_version = 3))]
pub struct TestModel {
    #[fmu_from_struct(parameter)]
    #[fmu_from_struct(start_value = 2.0)]
    /// Multiplied with the input to get the output
    pub gain: f64,
    /// The step number (starting at 1) where the model asks to terminate. Never if 0.
    pub terminate_at_step: i32,
    /// The step number where `do_step` returns an error. Never if 0.
    pub fail_at_step: i32,
    /// The step number where `do_step` panics. Never if 0.
    pub panic_at_step: i32,
    /// If true, `exit_initialization_mode` returns an error, which has another error as its source
    pub fail_initialization: bool,
    /// If true, `exit_initialization_mode` panics
    pub panic_initialization: bool,
    #[fmu_from_struct(start_value = "default label")]
    /// A string parameter, to test the string getters and setters
    pub label: String,

    #[fmu_from_struct(input)]
    pub input: f64,

    #[fmu_from_struct(output)]
    /// `gain * input`, updated in every step
    pub output: f64,
    /// The number of calls to `do_step`
    pub steps: i32,
    /// The start time from the experiment setup
    pub start_time: f64,
    /// The stop time from the experiment setup, or NaN if not defined
    pub stop_time: f64,
    /// The tolerance from the experiment setup, or NaN if not defined
    pub tolerance: f64,
    /// The `current_time` argument of the last call to `do_step`
    pub last_step_time: f64,
    /// The instance name from the instance information
    pub instance_name: String,
    /// The resource path from the instance information
    pub resource_path: String,

    /// Private field with a type that is not a path, which the macro must ignore. Previously, the
    /// search for the `FmuInfo` field made the macro panic for such fields.
    _private_array: [f64; 2],

    /// Private field with a custom `Default`, which panics if requested by the test, to test that
    /// a panic when the model is created is handled
    _panic_on_default: PanicOnDefault,
}

/// An error with a source, to test that the whole error chain is logged
#[derive(Debug)]
struct InitializationError(std::io::Error);

impl std::fmt::Display for InitializationError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter) -> std::fmt::Result {
        formatter.write_str("initialization failed")
    }
}

impl std::error::Error for InitializationError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        Some(&self.0)
    }
}

thread_local! {
    /// If true, `PanicOnDefault::default` panics. Thread local, so that the tests, which run in
    /// parallel threads, do not affect each other. The model is created on the thread that calls
    /// the instantiate function.
    static PANIC_ON_DEFAULT: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Makes the creation of the model with `Default` panic on the current thread, until it is set to
/// false again
pub fn set_panic_on_default(panic: bool) {
    PANIC_ON_DEFAULT.with(|flag| flag.set(panic));
}

struct PanicOnDefault;

impl Default for PanicOnDefault {
    fn default() -> Self {
        if PANIC_ON_DEFAULT.with(std::cell::Cell::get) {
            panic!("Default panicked (expected by the test)");
        }

        PanicOnDefault
    }
}

impl FmuFunctions for TestModel {
    fn exit_initialization_mode(&mut self, context: &InitializationContext) -> Result<(), FmuError> {
        if self.fail_initialization {
            let source = std::io::Error::new(std::io::ErrorKind::NotFound, "settings.json was not found");

            return Err(Box::new(InitializationError(source)));
        }

        if self.panic_initialization {
            panic!("panic in exit_initialization_mode (expected by the test)");
        }

        let experiment = &context.experiment;

        self.start_time = experiment.start_time;
        self.stop_time = experiment.stop_time.unwrap_or(f64::NAN);
        self.tolerance = experiment.tolerance.unwrap_or(f64::NAN);

        self.instance_name = context.instance.name.clone();
        self.resource_path = context.instance.resource_path.to_string_lossy().into_owned();

        Ok(())
    }

    fn do_step(&mut self, current_time: f64, _time_step: f64) -> Result<StepOutcome, FmuError> {
        self.steps += 1;
        self.last_step_time = current_time;

        if self.steps == self.fail_at_step {
            return Err(format!("failed at step {}", self.steps).into());
        }

        if self.steps == self.panic_at_step {
            panic!("panic at step {} (expected by the test)", self.steps);
        }

        self.output = self.gain * self.input;

        if self.steps == self.terminate_at_step {
            Ok(StepOutcome::Terminate)
        } else {
            Ok(StepOutcome::Continue)
        }
    }
}
