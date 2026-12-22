pub mod fmi_types;
pub mod unimplemented_functions;

use std::path::PathBuf;

#[derive(Debug, Default, Clone)]
/// Structure to store information about the FMU that will eventually be passed by some of the 
/// standard FMI functions. This structure can, optionally, be added to an struct that might need
/// the information to work properly. The main intended use case is to be able to load resources 
/// based on a path that is dependent on the location of the FMU
pub struct FmuInfo {
    /// The name of the FMU instance
    pub name: String,
    /// The path to the local resource folder
    pub resource_path: PathBuf,
}

#[derive(Debug, Default, Clone, Copy, PartialEq)]
/// The experiment setup given by the importer at the start of every simulation run. It is passed to
/// `FmuFunctions::exit_initialization_mode`.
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

/// Relative tolerance used when comparing time values from the importer with the time of the FMU.
/// Needed as the importer may compute the communication points in a different way than the FMU,
/// e.g., as `n * step_size` instead of summing the step sizes.
const RELATIVE_TIME_TOLERANCE: f64 = 1e-9;

#[doc(hidden)]
/// Wrapper around the user struct that is used as the actual FMU instance behind the instance
/// pointer passed to the importer. It makes it possible to store data that the FMI standard needs,
/// without requiring extra fields in the user struct. Only intended to be used by the derive macro.
pub struct FmuInstance<T> {
    /// The user struct that the macro is derived for
    pub model: T,
    /// Buffer for the strings returned by the string getter. The FMI standard requires that the
    /// returned strings are valid until a later function call on the same instance, so the memory
    /// is owned here and freed on the next call to the string getter (or when the instance is
    /// freed).
    pub string_buffer: Vec<std::ffi::CString>,
    /// The experiment setup of the current simulation run
    pub experiment: ExperimentSetup,
    /// The current simulation time of the FMU, i.e., the end time of the last successful step, or
    /// the start time if no step has been taken yet
    pub current_time: f64,
    /// True if the model has asked the importer to terminate the simulation
    pub terminated: bool,
}

impl<T> FmuInstance<T> {
    pub fn new(model: T) -> Self {
        Self {
            model,
            string_buffer: Vec::new(),
            experiment: ExperimentSetup::default(),
            current_time: 0.0,
            terminated: false,
        }
    }

    /// Stores the experiment setup from the importer, and sets the time to the start time.
    pub fn set_experiment(&mut self, experiment: ExperimentSetup) {
        self.experiment = experiment;
        self.current_time = experiment.start_time;
        self.terminated = false;
    }

    /// Resets the values that belong to a single simulation run, i.e., the experiment setup and
    /// the current time. Used when the instance is reset, as the importer must give a new
    /// experiment setup before the next run.
    pub fn reset_simulation_run(&mut self) {
        self.set_experiment(ExperimentSetup::default());
    }

    /// Checks that a step requested by the importer is valid, i.e.:
    /// - the step size is larger than zero
    /// - the step starts at the current time of the FMU (the start time for the first step, and
    ///   the end of the previous step otherwise)
    /// - the step does not end after the stop time, if defined
    ///
    /// Small differences, within a relative tolerance, are accepted, as the importer may compute
    /// the time in a different way than the FMU.
    pub fn is_valid_step(&self, current_communication_point: f64, communication_step_size: f64) -> bool {
        if !(communication_step_size > 0.0) || !current_communication_point.is_finite() {
            return false;
        }

        let tolerance = |a: f64, b: f64| {
            RELATIVE_TIME_TOLERANCE * a.abs().max(b.abs()).max(communication_step_size)
        };

        let start_difference = (current_communication_point - self.current_time).abs();

        if start_difference > tolerance(current_communication_point, self.current_time) {
            return false;
        }

        if let Some(stop_time) = self.experiment.stop_time {
            let end_time = current_communication_point + communication_step_size;

            if end_time - stop_time > tolerance(end_time, stop_time) {
                return false;
            }
        }

        true
    }
}

#[doc(hidden)]
/// Converts the resource path from the importer to a `PathBuf`. The format of the input depends on
/// the FMI version:
/// - FMI 2: a URI, typically on the form `file:///C:/path/to/resources` or
///   `file:///home/path/to/resources`, possibly with percent-encoded characters.
/// - FMI 3: a plain path.
///
/// A NULL pointer results in an empty path.
pub unsafe fn resource_path_from_c_str(
    resource_path: *const std::ffi::c_char,
    fmi_major_version: u32
) -> PathBuf {
    if resource_path.is_null() {
        return PathBuf::new();
    }

    let resource_path_string = std::ffi::CStr::from_ptr(resource_path)
        .to_string_lossy()
        .into_owned();

    if fmi_major_version == 2 {
        resource_path_from_uri(&resource_path_string)
    } else {
        PathBuf::from(resource_path_string)
    }
}

/// Converts a file URI to a `PathBuf`. Input that is not a file URI is interpreted as a plain path.
fn resource_path_from_uri(uri: &str) -> PathBuf {
    let path = if let Some(rest) = uri.strip_prefix("file://") {
        // Skip the authority, i.e., everything up to the first '/'. Usually empty or 'localhost'
        match rest.find('/') {
            Some(index) => &rest[index..],
            None => rest,
        }
    } else if let Some(rest) = uri.strip_prefix("file:") {
        rest
    } else {
        uri
    };

    let path = percent_decode(path);

    // Windows paths come on the form '/C:/path', where the first slash must be removed
    let bytes = path.as_bytes();
    let is_windows_drive_path = bytes.len() >= 3 &&
        bytes[0] == b'/' &&
        bytes[1].is_ascii_alphabetic() &&
        bytes[2] == b':';

    let path = if is_windows_drive_path {
        path[1..].to_string()
    } else {
        path
    };

    if cfg!(windows) {
        PathBuf::from(path.replace('/', "\\"))
    } else {
        PathBuf::from(path)
    }
}

/// Decodes percent-encoded characters in a URI, e.g., '%20' to ' '
fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut decoded: Vec<u8> = Vec::with_capacity(bytes.len());

    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok()
                .and_then(|s| u8::from_str_radix(s, 16).ok());

            if let Some(value) = hex {
                decoded.push(value);
                i += 3;
                continue;
            }
        }

        decoded.push(bytes[i]);
        i += 1;
    }

    String::from_utf8_lossy(&decoded).into_owned()
}

/// Functions that must be implemented for any struct that uses this derive macro. The only required
/// one is the `do_step`. The `exit_initialization_mode` has default behavior.
pub trait FmuFunctions {
    /// Steps the simulation forward in time. Necessary for all models.
    fn do_step(&mut self, current_time: f64, time_step: f64);

    /// Can be used to set internal (private) variables based on parameters from the model
    /// description file. It Does nothing by default. Can be overridden if some custom 
    /// initialization behavior is needed.
    ///
    /// The experiment setup from the importer (start time, and optionally stop time and tolerance)
    /// is passed as an argument. It is only available here, so models that need it later must
    /// store a copy in their own fields.
    fn exit_initialization_mode(&mut self, _experiment: &ExperimentSetup) {}
}

pub mod prelude {
    pub use std::ffi;
    pub use std::ptr;
    pub use std::path::PathBuf;
    pub use super::fmi_types::fmi3::*;
    pub use super::fmi_types::fmi2::*;
    pub use super::fmi_types::common::*;
    pub use super::unimplemented_functions::*;
    pub use super::FmuFunctions;
    pub use fmu_from_struct_derive::Fmu;
    pub use super::FmuInfo;
    pub use super::ExperimentSetup;
    pub use super::FmuInstance;
    pub use super::resource_path_from_c_str;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn expected(path: &str) -> PathBuf {
        if cfg!(windows) {
            PathBuf::from(path.replace('/', "\\"))
        } else {
            PathBuf::from(path)
        }
    }

    #[test]
    fn windows_uri() {
        assert_eq!(
            resource_path_from_uri("file:///C:/temp/my%20fmu/resources"),
            expected("C:/temp/my fmu/resources")
        );
    }

    #[test]
    fn unix_uri() {
        assert_eq!(
            resource_path_from_uri("file:///home/user/resources"),
            expected("/home/user/resources")
        );
    }

    #[test]
    fn uri_with_localhost_and_short_form() {
        assert_eq!(
            resource_path_from_uri("file://localhost/home/user/resources"),
            expected("/home/user/resources")
        );
        assert_eq!(
            resource_path_from_uri("file:/C:/temp/resources"),
            expected("C:/temp/resources")
        );
    }

    fn instance_with_experiment(stop_time: Option<f64>) -> FmuInstance<()> {
        let mut instance = FmuInstance::new(());
        instance.set_experiment(ExperimentSetup { start_time: 1.0, stop_time, tolerance: None });
        instance
    }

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

    #[test]
    fn first_step_must_start_at_start_time() {
        let instance = instance_with_experiment(None);

        assert!(instance.is_valid_step(1.0, 0.1));
        assert!(!instance.is_valid_step(0.0, 0.1));
        assert!(!instance.is_valid_step(1.1, 0.1));
    }

    #[test]
    fn steps_must_continue_from_the_previous_step() {
        let mut instance = instance_with_experiment(None);

        // Sum of step sizes in the FMU vs. n * step size in the importer
        for n in 0..1000 {
            let importer_time = 1.0 + n as f64 * 0.1;
            assert!(instance.is_valid_step(importer_time, 0.1), "step {}", n);
            instance.current_time += 0.1;
        }

        assert!(!instance.is_valid_step(instance.current_time + 0.1, 0.1));
        assert!(!instance.is_valid_step(instance.current_time - 0.1, 0.1));
    }

    #[test]
    fn step_size_must_be_positive() {
        let instance = instance_with_experiment(None);

        assert!(!instance.is_valid_step(1.0, 0.0));
        assert!(!instance.is_valid_step(1.0, -0.1));
        assert!(!instance.is_valid_step(1.0, f64::NAN));
        assert!(!instance.is_valid_step(f64::NAN, 0.1));
    }

    #[test]
    fn steps_can_not_go_past_stop_time() {
        let mut instance = instance_with_experiment(Some(2.0));

        assert!(instance.is_valid_step(1.0, 1.0));
        assert!(!instance.is_valid_step(1.0, 1.1));

        // Ending exactly at the stop time, with floating point errors, is accepted
        instance.current_time = 1.9000000000000001;
        assert!(instance.is_valid_step(instance.current_time, 0.1));
    }

    #[test]
    fn reset_forgets_the_experiment() {
        let mut instance = instance_with_experiment(Some(2.0));
        instance.current_time = 1.5;
        instance.terminated = true;

        instance.reset_simulation_run();

        assert_eq!(instance.experiment, ExperimentSetup::default());
        assert_eq!(instance.current_time, 0.0);
        assert!(!instance.terminated);
    }

    #[test]
    fn invalid_percent_encoding_is_kept() {
        assert_eq!(percent_decode("a%2"), "a%2");
        assert_eq!(percent_decode("a%zz"), "a%zz");
        assert_eq!(percent_decode("a%41"), "aA");
    }
}
