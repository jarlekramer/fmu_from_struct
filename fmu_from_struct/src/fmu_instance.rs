//! The FMU instance wrapper around the user struct, with the state that the FMI standard needs.

use crate::{ExperimentSetup, InitializationContext, InstanceInfo, Logger};

/// Relative tolerance used when comparing time values from the importer with the time of the FMU.
/// Needed as the importer may compute the communication points in a different way than the FMU,
/// e.g., as `n * step_size` instead of summing the step sizes.
const RELATIVE_TIME_TOLERANCE: f64 = 1e-9;

#[doc(hidden)]
/// Wrapper around the user struct that is used as the actual FMU instance behind the instance
/// pointer passed to the importer. It makes it possible to store data that the FMI standard needs,
/// without requiring extra fields in the user struct. Only intended to be used by the derive macro.
///
/// The struct is `repr(C)`, with the logger as the first field, so that functions that do not know
/// the type of the user struct can still get the logger from the instance pointer, with
/// `logger_from_instance_ptr`.
#[repr(C)]
pub struct FmuInstance<T> {
    /// Logs messages through the callback function from the importer. Must be the first field.
    pub logger: Logger,
    /// The user struct that the macro is derived for
    pub model: T,
    /// Buffer for the strings returned by the string getter. The FMI standard requires that the
    /// returned strings are valid until a later function call on the same instance, so the memory
    /// is owned here and freed on the next call to the string getter (or when the instance is
    /// freed).
    pub string_buffer: Vec<std::ffi::CString>,
    /// The information that is passed to `exit_initialization_mode`: the experiment setup of the
    /// current simulation run, and the information about the instance from instantiation
    pub context: InitializationContext,
    /// The current simulation time of the FMU, i.e., the end time of the last successful step, or
    /// the start time if no step has been taken yet
    pub current_time: f64,
    /// True if the model has asked the importer to terminate the simulation
    pub terminated: bool,
}

impl<T> FmuInstance<T> {
    pub fn new(model: T, instance_info: InstanceInfo, logger: Logger) -> Self {
        Self {
            logger,
            model,
            string_buffer: Vec::new(),
            context: InitializationContext {
                experiment: ExperimentSetup::default(),
                instance: instance_info,
            },
            current_time: 0.0,
            terminated: false,
        }
    }

    /// Stores the experiment setup from the importer, and sets the time to the start time.
    pub fn set_experiment(&mut self, experiment: ExperimentSetup) {
        self.context.experiment = experiment;
        self.current_time = experiment.start_time;
        self.terminated = false;
    }

    /// Resets the values that belong to a single simulation run, i.e., the experiment setup and
    /// the current time. Used when the instance is reset, as the importer must give a new
    /// experiment setup before the next run. The instance information is kept.
    pub fn reset_simulation_run(&mut self) {
        self.set_experiment(ExperimentSetup::default());
    }

    /// Checks that a step requested by the importer is valid, i.e.:
    /// - the model has not asked to terminate the simulation
    /// - the step size is larger than zero
    /// - the step starts at the current time of the FMU (the start time for the first step, and
    ///   the end of the previous step otherwise)
    /// - the step does not end after the stop time, if defined
    ///
    /// Small differences, within a relative tolerance, are accepted, as the importer may compute
    /// the time in a different way than the FMU.
    ///
    /// Returns the reason, as a message for the logger, if the step is not valid.
    pub fn check_step(&self, current_communication_point: f64, communication_step_size: f64) -> Result<(), String> {
        if self.terminated {
            return Err(
                "the model has asked to terminate the simulation, so no more steps can be taken \
                until the instance is reset".to_string()
            );
        }

        if !communication_step_size.is_finite() || communication_step_size <= 0.0 {
            return Err(format!(
                "the communication step size is {communication_step_size}, but it must be larger than zero"
            ));
        }

        if !current_communication_point.is_finite() {
            return Err(format!(
                "the current communication point is {current_communication_point}, which is not a finite number"
            ));
        }

        let tolerance = |a: f64, b: f64| {
            RELATIVE_TIME_TOLERANCE * a.abs().max(b.abs()).max(communication_step_size)
        };

        let start_difference = (current_communication_point - self.current_time).abs();

        if start_difference > tolerance(current_communication_point, self.current_time) {
            return Err(format!(
                "the step starts at {}, but the current time of the FMU is {}. The first step must \
                start at the start time, and the other steps at the end of the previous step.",
                current_communication_point,
                self.current_time,
            ));
        }

        if let Some(stop_time) = self.context.experiment.stop_time {
            let end_time = current_communication_point + communication_step_size;

            if end_time - stop_time > tolerance(end_time, stop_time) {
                return Err(format!(
                    "the step ends at {end_time}, which is after the stop time {stop_time}"
                ));
            }
        }

        Ok(())
    }
}

#[doc(hidden)]
/// Returns the logger of the FMU instance behind the instance pointer, or `None` if the pointer is
/// NULL. Used by functions that do not know the type of the user struct, e.g., the unimplemented
/// functions and `SetDebugLogging`.
///
/// # Safety
///
/// The pointer must be NULL or a pointer to an `FmuInstance`, as returned by the instantiate
/// functions, and the instance must not be used through other references while the returned
/// reference is alive.
pub unsafe fn logger_from_instance_ptr<'a>(instance_ptr: *mut std::ffi::c_void) -> Option<&'a mut Logger> {
    // FmuInstance is repr(C) with the logger as the first field, so the logger is at the start
    // of the instance, whatever the type of the user struct
    unsafe { instance_ptr.cast::<Logger>().as_mut() }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn instance_with_experiment(stop_time: Option<f64>) -> FmuInstance<()> {
        let mut instance = FmuInstance::new((), InstanceInfo::default(), Logger::default());
        instance.set_experiment(ExperimentSetup { start_time: 1.0, stop_time, tolerance: None });
        instance
    }

    #[test]
    fn first_step_must_start_at_start_time() {
        let instance = instance_with_experiment(None);

        assert!(instance.check_step(1.0, 0.1).is_ok());
        assert!(instance.check_step(0.0, 0.1).is_err());
        assert!(instance.check_step(1.1, 0.1).is_err());
    }

    #[test]
    fn steps_must_continue_from_the_previous_step() {
        let mut instance = instance_with_experiment(None);

        // Sum of step sizes in the FMU vs. n * step size in the importer
        for n in 0..1000 {
            let importer_time = 1.0 + n as f64 * 0.1;
            assert!(instance.check_step(importer_time, 0.1).is_ok(), "step {}", n);
            instance.current_time += 0.1;
        }

        assert!(instance.check_step(instance.current_time + 0.1, 0.1).is_err());
        assert!(instance.check_step(instance.current_time - 0.1, 0.1).is_err());
    }

    #[test]
    fn step_size_must_be_positive() {
        let instance = instance_with_experiment(None);

        assert!(instance.check_step(1.0, 0.0).is_err());
        assert!(instance.check_step(1.0, -0.1).is_err());
        assert!(instance.check_step(1.0, f64::NAN).is_err());
        assert!(instance.check_step(1.0, f64::INFINITY).is_err());
        assert!(instance.check_step(1.0, f64::NEG_INFINITY).is_err());
        assert!(instance.check_step(f64::NAN, 0.1).is_err());
    }

    #[test]
    fn steps_can_not_go_past_stop_time() {
        let mut instance = instance_with_experiment(Some(2.0));

        assert!(instance.check_step(1.0, 1.0).is_ok());
        assert!(instance.check_step(1.0, 1.1).is_err());

        // Ending exactly at the stop time, with floating point errors, is accepted
        instance.current_time = 1.9000000000000001;
        assert!(instance.check_step(instance.current_time, 0.1).is_ok());
    }

    #[test]
    fn no_steps_after_terminate() {
        let mut instance = instance_with_experiment(None);
        instance.terminated = true;

        assert!(instance.check_step(1.0, 0.1).is_err());
    }

    #[test]
    fn reset_forgets_the_experiment_but_not_the_instance_info() {
        let instance_info = InstanceInfo { name: "instance".to_string(), ..Default::default() };

        let mut instance = FmuInstance::new((), instance_info.clone(), Logger::default());
        instance.set_experiment(ExperimentSetup { start_time: 1.0, stop_time: Some(2.0), tolerance: None });
        instance.current_time = 1.5;
        instance.terminated = true;

        instance.reset_simulation_run();

        assert_eq!(instance.context.experiment, ExperimentSetup::default());
        assert_eq!(instance.context.instance, instance_info);
        assert_eq!(instance.current_time, 0.0);
        assert!(!instance.terminated);
    }

    #[test]
    fn logger_is_at_the_start_of_the_instance() {
        assert_eq!(std::mem::offset_of!(FmuInstance<()>, logger), 0);
        assert_eq!(std::mem::offset_of!(FmuInstance<u8>, logger), 0);
        assert_eq!(std::mem::offset_of!(FmuInstance<[f64; 7]>, logger), 0);

        let mut instance = FmuInstance::new(1.0_f64, InstanceInfo::default(), Logger::default());
        let instance_ptr = std::ptr::from_mut(&mut instance).cast::<std::ffi::c_void>();

        let logger = unsafe { logger_from_instance_ptr(instance_ptr) }.unwrap();
        assert!(std::ptr::eq(logger, &instance.logger));

        assert!(unsafe { logger_from_instance_ptr(std::ptr::null_mut()) }.is_none());
    }
}
