//! Example of how to make an functional mockup interface to a spring model.

pub use fmu_from_struct::prelude::*;

/// The actual spring model. The FMU is implemented as an interface to this model. Not strictly
/// speaking necessary for this simple example, but this design pattern is often useful for more
/// complex cases.
#[derive(Debug, Default, Clone)]
struct SpringModel {
    mass: f64,
    stiffness: f64,
    damping: f64,
    external_force: f64,
    position: f64,
    velocity: f64,
    acceleration: f64,
}

impl SpringModel {
    /// The do step function which calculates the next acceleration, velocity and position based on
    /// the current state of the model and the time step
    fn do_step(&mut self, time_step: f64) {
        let force = self.external_force - self.stiffness * self.position - self.damping * self.velocity;

        self.acceleration = if self.mass > 0.0 {
            force / self.mass
        } else {
            0.0
        };

        self.velocity += self.acceleration * time_step;
        self.position += self.velocity * time_step;
    }
}

// Ensure only one version is selected
#[cfg(all(feature = "fmi2", feature = "fmi3"))]
compile_error!("Features 'fmi2' and 'fmi3' are mutually exclusive. Please select only one.");

/// The `Fmu` derive also implements `Default`, with the start values from the attributes, so
/// `Default` must not be derived here.
#[derive(Fmu, Debug, Clone)]
#[cfg_attr(feature = "fmi2", fmu_from_struct(fmi_version = 2))]
#[cfg_attr(feature = "fmi3", fmu_from_struct(fmi_version = 3))]
pub struct Spring {
    #[fmu_from_struct(parameter)] 
    #[fmu_from_struct(start_value="1.0")]
    /// Every variable below this attribute will be a parameter. The start value for the mass 
    /// parameter will be equal to 1.0.
    /// **Note**: the start value must be written such that the string can automatically be parsed 
    /// into the right type by Rust
    pub mass: f64,
    pub stiffness: f64,
    pub damping: f64,
    #[fmu_from_struct(input)]  
    /// Every variable below this attribute will be an input.
    pub external_force: f64,
    #[fmu_from_struct(output)] 
    /// Every variable below this attribute will be an output.
    pub position: f64,
    pub velocity: f64,
    pub acceleration: f64,

    /// The model which gets an interface
    /// The option type is necessary as all fields must implement `Default`.
    /// Otherwise, it is impossible to initialize the model before parameters are set.
    spring_model: Option<SpringModel>,
}

impl FmuFunctions for Spring {
    /// Initialize the model after the fmi interface variables has been read and set.
    ///
    /// The context contains the information from the importer: the experiment setup (start time,
    /// stop time and tolerance) and the instance information (instance name and the path to the
    /// resources folder of the FMU, e.g., to load files that are packaged with the FMU). None of it
    /// is needed by this model. Models that need the values later, e.g., in `do_step`, must store
    /// a copy in their own fields.
    fn exit_initialization_mode(&mut self, _context: &InitializationContext) -> Result<(), FmuError> {
        self.spring_model = Some(
            SpringModel {
                mass: self.mass,
                stiffness: self.stiffness,
                damping: self.damping,
                external_force: self.external_force,
                position: self.position,
                velocity: self.velocity,
                acceleration: self.acceleration,
            }
        );

        Ok(())
    }
    
    /// Set necessary variables on the model, run do step, and then read the output. Returns an error
    /// if the model is not initialized, which makes the FMU return an error to the importer.
    fn do_step(&mut self, _current_time: f64, time_step: f64) -> Result<StepOutcome, FmuError> {
        if let Some(ref mut model) = self.spring_model {
            model.external_force = self.external_force;

            model.do_step(time_step);

            self.acceleration = model.acceleration;
            self.velocity     = model.velocity;
            self.position     = model.position;

            Ok(StepOutcome::Continue)
        } else {
            Err("Model not initialized!".into())
        }
    }
}
