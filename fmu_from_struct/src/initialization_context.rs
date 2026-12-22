//! The information from the importer that is passed to the model when it is initialized.

use crate::{ExperimentSetup, InstanceInfo};

#[derive(Debug, Default, Clone, PartialEq)]
#[non_exhaustive]
/// The information from the importer that is passed to `FmuFunctions::exit_initialization_mode`.
///
/// The values are only passed there, so models that need them later, e.g., in `do_step`, must
/// store a copy in their own fields.
///
/// The struct is `non_exhaustive`, so that more information can be added later without breaking
/// existing models. To create one, e.g., in tests, use `InitializationContext::default()` and set
/// the fields:
///
/// ```
/// use fmu_from_struct::prelude::*;
///
/// let mut context = InitializationContext::default();
/// context.experiment.start_time = 1.0;
/// context.instance.resource_path = PathBuf::from("path/to/resources");
/// ```
pub struct InitializationContext {
    /// The experiment setup of the current simulation run (start time, and optionally stop time
    /// and tolerance). Given again by the importer after a `Reset`.
    pub experiment: ExperimentSetup,
    /// Information about the instance (name and resource path), given when the instance is
    /// created. The same after a `Reset`.
    pub instance: InstanceInfo,
}
