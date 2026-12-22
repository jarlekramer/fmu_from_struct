pub mod fmi_types;
pub mod unimplemented_functions;
pub mod debug_logging;

mod experiment_setup;
mod fmu_functions;
mod fmu_instance;
mod initialization_context;
mod instance_info;
mod logger;

pub use experiment_setup::ExperimentSetup;
pub use fmu_functions::{FmuError, FmuFunctions, StepOutcome};
pub use fmu_instance::{logger_from_instance_ptr, FmuInstance};
pub use initialization_context::InitializationContext;
pub use instance_info::InstanceInfo;
#[doc(hidden)]
pub use logger::{error_message, panic_message, LogCategory, Logger};

pub mod prelude {
    pub use std::ffi;
    pub use std::ptr;
    pub use std::path::PathBuf;
    pub use super::fmi_types::fmi3::*;
    pub use super::fmi_types::fmi2::*;
    pub use super::fmi_types::common::*;
    pub use super::unimplemented_functions::*;
    pub use super::debug_logging::*;
    pub use super::FmuFunctions;
    pub use super::FmuError;
    pub use super::StepOutcome;
    pub use fmu_from_struct_derive::Fmu;
    pub use super::InitializationContext;
    pub use super::ExperimentSetup;
    pub use super::InstanceInfo;
    pub use super::FmuInstance;
    pub use super::{Logger, LogCategory, error_message, logger_from_instance_ptr, panic_message};
}
