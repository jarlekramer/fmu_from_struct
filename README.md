# fmu_from_struct
A derive macro for automatically setting up FMU models in Rust

## Development Status
**WARNING:** This crate is still in development. Bugs can be expected in the current version and breaking changes are to be expected in future versions. The reason it is released openly is mostly to allow people interested in the purpose of this crate (see below) to contribute to and comment on the development.

Only the most fundamental functionality in the FMI standard is so far implemented (see [Supported FMI Features](#supported-fmi-features) for details). However, this is often enough for simple models and use cases. The library is therefore used to implement FMUs from Rust code in separate projects related to maritime research. One example is an FMU-version of the [Stormbird library](https://github.com/NTNU-IMT/stormbird). The basic functionality seems to work as intended.

## Purpose
Automate the implementation of a functional mockup interface for models written in Rust. That is, automatically generate everything from initialization, setters and getters, model description files and everything else needed for an FMI-model. The only thing you have to write is the do-step function. Custom initialization functionality is also possible, but optional (only required sometimes)

Co-simulation is seen as the primary use case for this macro and is currently the only supported type of implementation. Model exchange may be added in the future if there is a need or interest from users.

Only versions 2 and 3 of the FMI standard are supported, with no plans to add support for version 1. Due to how this code is used in other projects by the developer, version 2 is tested more than version 3, and may be considered the safer choice. However, version 3 is theoretically supported in the same way, just not tested as thoroughly.

## Minimal Example
The crate must be compiled as a dynamic library. In `Cargo.toml`:

```toml
[package]
name = "gain_adder"
version = "0.1.0"
edition = "2021"

[lib]
crate-type = ["cdylib"]

[dependencies]
fmu_from_struct = "0.3"
```

In `src/lib.rs`:

```rust
use fmu_from_struct::prelude::*;

#[derive(Fmu)]
#[fmu_from_struct(fmi_version = 2)]
pub struct GainAdder {
    #[fmu_from_struct(parameter)]
    #[fmu_from_struct(start_value = 1.0)]
    pub gain: f64,
    #[fmu_from_struct(input)]
    pub a: f64,
    pub b: f64,
    #[fmu_from_struct(output)]
    pub sum: f64,
}

impl FmuFunctions for GainAdder {
    fn do_step(&mut self, _current_time: f64, _time_step: f64) -> Result<StepOutcome, FmuError> {
        self.sum = self.gain * (self.a + self.b);

        Ok(StepOutcome::Continue)
    }
}
```

The most important rules are:
- Every `pub` field becomes an FMI variable. Private fields are ignored by the interface, and can be used for internal state.
- The causality attributes `parameter`, `input` and `output` apply to the field they are placed on *and all following fields*, until a new causality attribute is given. Fields are parameters by default. In the example above, `a` and `b` are both inputs.
- The `start_value` attribute sets the start value of a field, both in the model description and in the model itself. Fields without a start value get the value from `Default` for their type.
- The macro implements `Default` for the struct, with the start values above, so `Default` must not be derived or implemented manually. All fields, also the private ones, must therefore have types that implement `Default`. The model is created with `Default` when it is instantiated and when it is reset by the importer. State that can not be created this way can be set up in `exit_initialization_mode` instead, e.g., by using an `Option` field.
- The supported field types are `f64`, `i32`, `bool` and `String`. FMI 3 also supports `f32`, `i8`, `i16`, `i64`, `u8`, `u16`, `u32` and `u64`.
- The `FmuFunctions` trait requires `do_step`, which returns:
  - `Ok(StepOutcome::Continue)` when the step was successful.
  - `Ok(StepOutcome::Terminate)` when the step was successful, but the model asks the importer to stop the simulation (e.g., because an end condition is reached).
  - `Err(...)` when the step failed. The error type, `FmuError`, is a boxed error, so the `?` operator works with any error type, and a string can be used with `Err("message".into())`. The FMU then returns an error to the importer, and the simulation stops. Panics are treated the same way.
- The trait also has an optional `exit_initialization_mode` function, which can be used to set up internal state from the parameters before the simulation starts. It gets the information from the importer as an argument, in an `InitializationContext` with two fields:
  - `experiment` (`ExperimentSetup`): the start time, and optionally the stop time and the tolerance for internal solvers.
  - `instance` (`InstanceInfo`): the instance name, and the path to the `resources` folder of the FMU, e.g., to load files that are packaged with the FMU.

  The values are only passed here, so store a copy in the struct if they are needed later. It returns `Result<(), FmuError>`, so the model can reject, e.g., invalid parameters or missing files. For example:

  ```rust
  fn exit_initialization_mode(&mut self, context: &InitializationContext) -> Result<(), FmuError> {
      let settings = std::fs::read_to_string(context.instance.resource_path.join("settings.json"))?;
      // ...
      Ok(())
  }
  ```
- The FMU itself checks that each step starts where the previous one ended (the start time for the first step), and returns an error if a step would go past the stop time.
- The reason for every error is sent to the importer through the logger callback in the FMI standard. This includes the errors and panics from `do_step` and `exit_initialization_mode`, with the source chain of the error, and the errors found by the FMU itself, e.g., a step that does not start at the right time. The messages start with the FMI function, e.g., `fmi2DoStep: do_step failed at time 0.5: ...`. As the standard requires, nothing is logged unless the importer turns on logging, with `loggingOn` at instantiation or with `SetDebugLogging`. In FMPy, use `simulate_fmu(..., debug_logging=True)`, or `instantiate(loggingOn=True)` with `FMU2Slave`. The log categories are `logStatusError` and `logStatusDiscard`. The model can not log its own messages yet.

## Building the FMU
Running `cargo build` compiles the shared library and writes the generated model description to `target/fmu/<crate_name>/modelDescription.xml`, where it can be inspected. The same model description is also embedded in the compiled library. The file is only rewritten when the crate is recompiled, so after switching between, e.g., debug and release builds, it may show the description from a different build than the latest one. The embedded copy always matches the library it is in, and is the one that ends up in the FMU.

To build *and* package everything into an FMU file, use the cargo subcommand [cargo-fmu-from-struct](https://github.com/jarlekramer/fmu_from_struct/tree/main/cargo-fmu-from-struct), run from the crate folder:

```
cargo install cargo-fmu-from-struct
cargo fmu-from-struct --release
```

This gives `target/fmu/release/GainAdder.fmu`. All arguments except the ones below are passed on to `cargo build` (e.g., `--release`, `-p`, `--features`, `--target`). Options:
- `--resources <PATH>`: folder to include as the `resources` folder in the FMU. By default, the `resources` folder in the crate is used, if it exists. Otherwise, the FMU gets an empty `resources` folder.
- `-o, --output <PATH>`: path of the generated FMU file.

A plain `cargo build` can not produce the FMU on its own, as cargo has no way to run code after a build is finished.

## Getting Started
The [examples](https://github.com/jarlekramer/fmu_from_struct/tree/main/examples) folder contains more complete examples of how to use this macro. Each example has a Python script that runs the FMU with [FMPy](https://github.com/CATIA-Systems/FMPy). The examples are:

- [spring](https://github.com/jarlekramer/fmu_from_struct/tree/main/examples/spring): a simple spring model, and the best place to start. It shows the most important ways to use the macro, including how to use `exit_initialization_mode` and how to select the FMI version with cargo features.
- [tabulated_value](https://github.com/jarlekramer/fmu_from_struct/tree/main/examples/tabulated_value): outputs a value interpolated from a table in a CSV file. It shows how to use a file that is packaged in the `resources` folder of the FMU, through the resource path given to `exit_initialization_mode`, and how to return errors from `exit_initialization_mode`, e.g., if the file is missing.

For a larger, real-world example, see the [stormbird lifting line FMU](https://github.com/NTNU-IMT/stormbird/tree/main/interfaces/fmus/stormbird_lifting_line) in an external repository. It is more complex than the examples above, but uses the same basic steps and architecture.

## Supported FMI Features
The table below lists the main features of the FMI standard, whether they exist in FMI 2.0 and FMI 3.0, and whether `fmu_from_struct` supports them. Features that exist in both versions are given a common name, with the version-specific names in the FMI columns.

Symbols: ✅ supported, ⚠️ partially supported (see the note), ❌ not supported, – not part of this FMI version.

Functions for features that are not supported are still exported, as the standard requires all functions to be present. They return `Error`, and log the reason, except where noted.

| Feature | FMI 2.0 | FMI 3.0 | fmu_from_struct |
|---|---|---|---|
| **Interface types** | | | |
| Co-simulation | ✅ | ✅ | ✅ |
| Model exchange | ✅ | ✅ | ❌ Instantiation fails |
| Scheduled execution | – | ✅ | ❌ Instantiation fails |
| **Variable types** | | | |
| 64-bit floating point | ✅ `Real` | ✅ `Float64` | ✅ `f64` |
| 32-bit floating point | – | ✅ `Float32` | ✅ `f32` (FMI 3) |
| 32-bit signed integer | ✅ `Integer` | ✅ `Int32` | ✅ `i32` |
| Other integer types | – | ✅ `Int8`, `Int16`, `Int64`, `UInt8`, `UInt16`, `UInt32`, `UInt64` | ✅ `i8`, `i16`, `i64`, `u8`, `u16`, `u32`, `u64` (FMI 3) |
| Boolean | ✅ `Boolean` | ✅ `Boolean` | ✅ `bool` |
| String | ✅ `String` | ✅ `String` | ✅ `String` |
| Enumeration | ✅ | ✅ | ❌ |
| Binary | – | ✅ | ❌ |
| Clock | – | ✅ | ❌ |
| Arrays | – | ✅ `Dimension` | ❌ Only scalars |
| **Causality** | | | |
| Parameter | ✅ `parameter` | ✅ `parameter` | ✅ |
| Input | ✅ `input` | ✅ `input` | ✅ |
| Output | ✅ `output` | ✅ `output` | ✅ |
| Local variable | ✅ `local` | ✅ `local` | ❌ Private fields are not exposed |
| Calculated parameter | ✅ `calculatedParameter` | ✅ `calculatedParameter` | ❌ |
| Independent variable (time) | ✅ `independent` (implicit if not given) | ✅ `independent` | ⚠️ FMI 3: `time` is declared and can be read. FMI 2: implicit |
| Structural parameter (e.g., array sizes) | – | ✅ `structuralParameter` | ❌ |
| **Variable attributes** | | | |
| Start value | ✅ | ✅ | ✅ `start_value`, or the value from `Default` |
| Variability | ✅ `constant`, `fixed`, `tunable`, `discrete`, `continuous` | ✅ Same as FMI 2 | ⚠️ Fixed by causality: `fixed` for parameters, `discrete` for inputs and outputs. No tunable parameters |
| Initialization kind | ✅ `initial` | ✅ `initial` | ❌ The default from the standard is used |
| Description | ✅ | ✅ | ❌ |
| Units and display units | ✅ `UnitDefinitions` | ✅ `UnitDefinitions` | ❌ |
| Type definitions | ✅ `TypeDefinitions`, `declaredType` | ✅ `TypeDefinitions`, `declaredType` | ❌ |
| Min, max and nominal values | ✅ | ✅ | ❌ |
| Aliases | ✅ Shared value reference | ✅ `Alias` element | ❌ |
| Derivative relations (`derivative`, `reinit`) | ✅ | ✅ | ❌ |
| **Model description** | | | |
| Unique model id, checked at instantiation | ✅ `guid` | ✅ `instantiationToken` | ✅ Computed from the content of the model description |
| Model information (`description`, `author`, `version`, `copyright`, `license`, ...) | ✅ | ✅ | ❌ |
| Default experiment | ✅ `DefaultExperiment` | ✅ `DefaultExperiment` | ❌ |
| Log categories | ✅ `LogCategories` | ✅ `LogCategories` | ✅ `logStatusError` and `logStatusDiscard` |
| Model structure (outputs and initial unknowns) | ✅ `Outputs`, `InitialUnknowns` | ✅ `Output`, `InitialUnknown` | ⚠️ Listed without dependencies, which means that they may depend on all inputs and parameters |
| Vendor annotations | ✅ `VendorAnnotations` | ✅ `Annotations` | ❌ |
| Terminals and icons | ✅ Since 2.0.4 | ✅ | ❌ |
| Build configuration (for source code FMUs) | ✅ `SourceFiles`, `buildDescription.xml` | ✅ `buildDescription.xml` | ❌ |
| **Common functions** | | | |
| Instantiation and freeing of instances | ✅ | ✅ | ✅ Several instances per process are supported |
| Experiment setup (start time, stop time, tolerance) | ✅ `fmi2SetupExperiment` | ✅ Arguments to `fmi3EnterInitializationMode` | ✅ Passed to `exit_initialization_mode`. The stop time is enforced in `DoStep` |
| Initialization mode | ✅ | ✅ | ✅ Custom code in `exit_initialization_mode` |
| Configuration mode | – | ✅ `fmi3EnterConfigurationMode` | ❌ |
| Terminate | ✅ | ✅ | ⚠️ Returns `OK`, without calling the model |
| Reset | ✅ | ✅ | ✅ The model is created again from `Default`, with the start values, as after instantiation |
| Getting and setting variable values | ✅ | ✅ | ✅ All supported variable types |
| Logging (logger callback and `SetDebugLogging`) | ✅ | ✅ | ⚠️ The reason for every status that is not `OK` is logged, including the errors from the model, if the importer turns on logging. The model can not log its own messages yet |
| Getting and setting the FMU state | ✅ `canGetAndSetFMUstate` | ✅ `canGetAndSetFMUState` | ❌ |
| Serialization of the FMU state | ✅ `canSerializeFMUstate` | ✅ `canSerializeFMUState` | ❌ |
| Directional derivatives | ✅ `providesDirectionalDerivative` | ✅ `providesDirectionalDerivatives` | ❌ |
| Adjoint derivatives | – | ✅ `providesAdjointDerivatives` | ❌ |
| Variable dependencies at run time | – | ✅ `fmi3GetVariableDependencies` | ❌ |
| Event mode and discrete state updates | ⚠️ Model exchange only | ✅ | ❌ |
| **Co-simulation** | | | |
| Taking a step | ✅ `fmi2DoStep` | ✅ `fmi3DoStep` | ✅ Custom code in `do_step`. The time of each step is checked |
| Variable communication step size | ✅ `canHandleVariableCommunicationStepSize` | ✅ `canHandleVariableCommunicationStepSize` | ✅ |
| Fixed internal step size | – | ✅ `fixedInternalStepSize` | ❌ |
| Model asks to terminate the simulation | ✅ `fmi2Discard` and `fmi2Terminated` status | ✅ `terminateSimulation` output of `fmi3DoStep` | ✅ `StepOutcome::Terminate` |
| Status information after a step | ✅ `fmi2GetStatus` and similar | ✅ Output arguments of `fmi3DoStep` | ⚠️ FMI 2: only `fmi2LastSuccessfulTime` and `fmi2Terminated` |
| Asynchronous steps | ✅ `canRunAsynchronuously`, `fmi2CancelStep` | – | ❌ |
| Input derivatives (interpolation of inputs) | ✅ `canInterpolateInputs` | – | ❌ |
| Output derivatives | ✅ `maxOutputDerivativeOrder` | ✅ `maxOutputDerivativeOrder` | ❌ |
| Event mode in co-simulation | – | ✅ `hasEventMode` | ❌ Instantiation fails if requested |
| Early return from a step | – | ✅ `mightReturnEarlyFromDoStep`, `canReturnEarlyAfterIntermediateUpdate` | ❌ |
| Intermediate update callback | – | ✅ `providesIntermediateUpdate` | ❌ |
| **Packaging (with `cargo-fmu-from-struct`)** | | | |
| FMU zip file with model description and binary | ✅ | ✅ | ✅ |
| Resources folder | ✅ | ✅ | ✅ The path is passed to `exit_initialization_mode`, in `InitializationContext::instance` |
| Binaries for several platforms in one FMU | ✅ | ✅ | ❌ One platform per FMU |
| Source code FMUs | ✅ | ✅ | ❌ |
| Documentation, licenses and other optional folders | ✅ `documentation`, `licenses`, `extra` | ✅ `documentation`, `licenses`, `extra` | ❌ |

## Folder Structure
This repository contains several related crates. This README is the main documentation for all of them.
- `fmu_from_struct` contains the high-level rust code for the macro (mainly prelude and traits). This is the crate to depend on.
- `fmu_from_struct_derive` contains the actual derive macro logic (must be a separate crate). It is re-exported by `fmu_from_struct`, and should not be used directly.
- `cargo-fmu-from-struct` contains a cargo subcommand that builds a crate using the macro and packages the result into a single zip file that follows the FMI standard.
- `package_fmu_after_build` contains the old packaging tool, which is deprecated and replaced by `cargo-fmu-from-struct`. It only works with `fmu_from_struct` 0.2.x and earlier.
- `examples` contains simple examples of how to use the macro
- `test_fmus` contains test models and tests that call the generated FMI functions directly, for both FMI 2 and FMI 3

## Contribute
If you would like to contribute, that's great! Please contact the repository owner for an informal discussion about how and what.

If you only would like to raise an issue, feel free to create one in this repository. However, no promises on when it will be fixed...

## License
This macro is licensed under the MIT License. See [LICENSE](https://github.com/jarlekramer/fmu_from_struct/blob/main/LICENSE) or https://opensource.org/license/MIT for details.
