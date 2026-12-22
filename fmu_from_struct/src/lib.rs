pub mod fmi_types;
pub mod unimplemented_functions;

mod experiment_setup;
mod fmu_functions;
mod fmu_info;
mod fmu_instance;

pub use experiment_setup::ExperimentSetup;
pub use fmu_functions::{FmuError, FmuFunctions, StepOutcome};
pub use fmu_info::{resource_path_from_c_str, FmuInfo};
pub use fmu_instance::FmuInstance;

pub mod prelude {
    pub use std::ffi;
    pub use std::ptr;
    pub use std::path::PathBuf;
    pub use super::fmi_types::fmi3::*;
    pub use super::fmi_types::fmi2::*;
    pub use super::fmi_types::common::*;
    pub use super::unimplemented_functions::*;
    pub use super::FmuFunctions;
    pub use super::FmuError;
    pub use super::StepOutcome;
    pub use fmu_from_struct_derive::Fmu;
    pub use super::FmuInfo;
    pub use super::ExperimentSetup;
    pub use super::FmuInstance;
    pub use super::resource_path_from_c_str;
}
