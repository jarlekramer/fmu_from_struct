# Proper handling of FMI inputs and outputs

Target version: 0.4.0 (breaking changes are accepted)

## Background

Several arguments to the generated FMI functions are currently ignored, and some output arguments
are never written. This is mostly harmless in normal use, but it can matter for strict importers
and for models that need the information. The update is triggered by a GitHub issue about
`fmi3DoStep`, but it also covers other similar problems found when looking at all the generated
functions.

References used for this plan:
- FMI 2.0.5 specification (PDF), sections 2.1.3, 2.1.6, 2.2.5, 4.2.2 and 4.2.3
- FMI 3.0.2 specification, <https://fmi-standard.org/docs/3.0.2/>, sections 2.2.4, 2.3.1, 2.3.2,
  2.4.6, 2.4.7.4 and 4.2.1

### The GitHub issue

`fmi3DoStep` returns `FmiStatus::Ok` without writing its four output arguments
(`eventHandlingNeeded`, `terminateSimulation`, `earlyReturn` and `lastSuccessfulTime`). Importers
that do not initialize these values may read uninitialized memory, and interpret it as an event, a
termination request, an early return or a wrong time. The generator is
`fmu_from_struct_derive/src/do_step.rs`.

Expected behavior for an ordinary successful step: the three flags are `false`, and
`lastSuccessfulTime = currentCommunicationPoint + communicationStepSize`. NULL output pointers
should give `Error`.

## Decisions

- **`do_step` must return a result.** The `FmuFunctions::do_step` signature changes, so that every
  model explicitly reports how the step went. This is preferred over an optional second method,
  which would hide the feature.
- **The experiment setup is passed to `exit_initialization_mode`** (option B in the discussion).
  The values (`startTime`, `stopTime`, `tolerance`) are always stored in the internal
  `FmuInstance` wrapper, as the generated code needs them to follow the standard. The user struct
  only gets a copy as an argument to `exit_initialization_mode`, and it is up to the user to store
  the values in their own fields if they are needed later. `FmuInfo` is not used for this, as it is
  set at instantiation and kept across `Reset`, while the experiment values belong to a single
  simulation run and must be forgotten on `Reset`.
  - Later change: the `FmuInfo` field is replaced by `InstanceInfo`, which is stored in
    `FmuInstance` and passed to `exit_initialization_mode` together with the experiment setup, in
    an `InitializationContext` (`context.experiment` and `context.instance`). Only the experiment
    setup is forgotten on `Reset`.

### Summary of the standard on the experiment setup

- FMI 2 sends the values with `fmi2SetupExperiment` (after `fmi2Instantiate`, before
  `fmi2EnterInitializationMode`). FMI 3 sends them as arguments to `fmi3EnterInitializationMode`.
  After a reset, they are sent again before the next run.
- `startTime` is binding: it is the initial value of the independent variable, and the first
  `DoStep` must have `currentCommunicationPoint == startTime`.
- `stopTime` is binding when defined: "if the environment tries to compute past stopTime the FMU
  has to return Error".
- `tolerance` is a suggestion for internal integrators. "An FMU for Co-Simulation might ignore this
  argument."
- `<DefaultExperiment>` in the model description is the opposite direction: suggested values from
  the FMU to the importer, which "may ignore this information". Not part of this plan (see "Possible
  later work").

## Plan

### Step 1: Fix the GitHub issue and store the simulation time

Status: done. Verified manually with a ctypes script based on the issue (FMI 3) and a similar one for
FMI 2. The automated tests are still to be written (see "Tests").

- [x] Add fields to `FmuInstance`: `start_time: f64`, `stop_time: Option<f64>`,
  `tolerance: Option<f64>` and `current_time: f64`. They are reset by `fmi*Reset`.
- [x] `fmi3DoStep`: return `Error` if any of the output pointers are NULL. Always write the outputs
  before returning:
  - Successful step: `eventHandlingNeeded = false`, `earlyReturn = false`,
    `terminateSimulation` according to the result from `do_step` (step 4, `false` until then),
    `lastSuccessfulTime = currentCommunicationPoint + communicationStepSize`.
  - Error or panic: flags set to `false` and `lastSuccessfulTime = currentCommunicationPoint`. The
    standard says the outputs are undefined after `Error`, but writing them is safer.
- [x] Add a NULL check of the instance pointer to the shared `get_instance` code, so that all
  generated functions return `Error` (or do nothing, for functions without a status) instead of
  dereferencing NULL. Currently only `Reset` and `FreeInstance` check it.

### Step 2: Check the inputs

Status: done. Verified manually with ctypes scripts for both FMI versions, and by simulating the
spring example (FMI 2 and FMI 3) with FMPy's `simulate_fmu` and `validate_fmu`.

- [x] `fmi2Instantiate`: return NULL if `fmuType` is not `fmi2CoSimulation`. The argument is now
  taken as an `i32`, as an invalid value from the importer would be undefined behaviour for a Rust
  enum.
- [x] `fmi2Instantiate` / `fmi3InstantiateCoSimulation`: return NULL if the `fmuGUID` /
  `instantiationToken` does not match the one in the model description. `generate_model_description`
  now returns the id together with the XML, and the id is inserted in the generated code.
  - Decided from the standard: NULL is also rejected. FMI 2.0.5 (section 2.1.5): the guid "must be
    identical to the one stored inside the fmi2Instantiate function" and "This argument cannot be
    null". FMI 3.0.2 (sections 2.3.1 and 2.4.1): the token "may be used by the FMU to check that the
    XML file is compatible", and "must not be a NULL pointer".
- [x] `fmi3InstantiateCoSimulation`: return NULL if `eventModeUsed` is `true`. FMI 3.0.2 (section
  2.3.1): "The flag may only be fmi3True, if hasEventMode = true, otherwise the FMU must raise an
  error." `earlyReturnAllowed` is still ignored, as the FMU never returns early.
- [x] FMI 3 getters and setters: return `Error` if `nValues != nValueReferences`. FMI 3.0.2
  (section 2.2.7.2): `nValues` "is only equal to nValueReferences if all valueReferences point to
  scalar variables" and "is added to enable memory safety and other sanity checks".
- [x] Added (not in the original plan): all getters and setters return `Error` if the value
  reference array or the value array is NULL while `nValueReferences > 0`.

Notes for later:
- The standard also says that `instanceName` must not be NULL or empty, which is not checked. An
  empty name is currently accepted, which seems harmless.
- The standard says that the FMU should call the logger with the reason when instantiation fails.
  This is not possible until logging is supported.
- Getters and setters for a type with no variables always return `Error`, also for
  `nValueReferences = 0`. Could return `Ok` for empty calls instead.

### Step 3: Experiment setup and time

Status: done. Verified with unit tests of the time checks in `fmu_from_struct`, ctypes scripts for
both FMI versions (FMI 3 with a throwaway crate without `f64` fields, which copies the experiment
setup to its outputs), FMPy's `simulate_fmu` with different start times, stop times and step
sizes, and the spring example's `test_run.py`.

- [x] Added a public `ExperimentSetup` struct in `fmu_from_struct` (in the prelude), with
  `start_time: f64`, `stop_time: Option<f64>` and `tolerance: Option<f64>`. `FmuInstance` stores
  it in an `experiment` field, instead of the separate fields from step 1. `FmuInstance` also got
  a `terminated` field for step 4.
- [x] Moved `fmi2SetupExperiment` from the unimplemented functions to the derive macro. It stores
  the values in `FmuInstance`.
- [x] `fmi3EnterInitializationMode` stores its arguments in `FmuInstance`.
- [x] `current_time = start_time` when the setup is received (`FmuInstance::set_experiment`).
- [x] Changed the trait method to
  `fn exit_initialization_mode(&mut self, experiment: &ExperimentSetup)` (default does nothing).
  The spring example and the README are updated.
- [x] `DoStep` checks, both versions, in `FmuInstance::is_valid_step`. The model is not called if
  they fail, and the time is unchanged:
  - `currentCommunicationPoint` must be equal to `current_time`. Decided: `Error` on mismatch.
    FMI 2.0.5 (section 4.2.2): the first `currentCommunicationPoint` "must be equal to startTime",
    and the importer and the FMU "have to be consistent with respect to each other". FMI 3.0.2
    (section 2.2.4): "When detecting illegal arguments [...] the FMU must return fmi3Error."
  - `Error` if the step ends after a defined `stop_time`.
  - `Error` if `communicationStepSize` is not larger than zero, or if any of the times are NaN.
  - The time comparisons use a relative tolerance of `1e-9` (relative to the largest of the
    times and the step size), as the importer may compute the communication points differently
    than the FMU, e.g., as `n * step_size`.
- [x] The FMI 3 `time` variable (value reference 0) is readable with `fmi3GetFloat64`, also for
  models without `f64` fields. Setting it returns `Error`.
- [x] FMI 2: `fmi2GetRealStatus(fmi2LastSuccessfulTime)` and `fmi2GetBooleanStatus(fmi2Terminated)`
  are generated by the macro. Other status kinds give `Discard`, as do `fmi2GetStatus`,
  `fmi2GetIntegerStatus` and `fmi2GetStringStatus`, which were changed from `Error`. The status
  kind is now taken as an `i32` in all of them, to avoid undefined behaviour for invalid values.

### Step 4: `do_step` returns a result

Status: done. Verified with a unit test (no steps after terminate), ctypes scripts for both FMI
versions with a throwaway crate where parameters decide when it terminates, returns an error or
panics, and FMPy's `simulate_fmu` with the same crate (FMPy stops the simulation at the step where
the model terminates, for both FMI versions). The spring example still passes FMPy's validation
and simulation, and `test_run.py`.

Decided design:

```rust
pub type FmuError = Box<dyn std::error::Error + Send + Sync>;

pub enum StepOutcome {
    /// The step was completed, and the simulation can continue
    Continue,
    /// The step was completed, but the model asks the importer to stop the simulation
    Terminate,
}

pub trait FmuFunctions {
    fn do_step(&mut self, current_time: f64, time_step: f64) -> Result<StepOutcome, FmuError>;

    fn exit_initialization_mode(&mut self, experiment: &ExperimentSetup) -> Result<(), FmuError> {
        Ok(())
    }
}
```

- `FmuError` is a boxed error alias, so `?` works with any error type and strings can be used with
  `Err("message".into())`. The message is dropped for now, and is meant to be logged when logging
  is supported.
- `StepOutcome` is an enum rather than a `bool`, so that the returns are readable and new variants
  (e.g., events or early return) can be added later.

How the result is mapped to the FMI functions:

| Result | FMI 2 | FMI 3 |
|---|---|---|
| `Ok(Continue)` | `fmi2OK` | `fmi3OK`, `terminateSimulation = false` |
| `Ok(Terminate)` | `fmi2Discard`, `fmi2Terminated = true` and `fmi2LastSuccessfulTime` = end of step | `fmi3OK`, `terminateSimulation = true` |
| `Err(_)` | `fmi2Error` | `fmi3Error` |
| panic | `fmi2Error` | `fmi3Error` |

`Discard` is not used for errors. In FMI 3 it means that the FMU is in the same state as before
the call, which the macro can not guarantee for user code, and retrying is only possible with
`GetFMUState`/`SetFMUState`, which are not implemented.

- [x] Added `FmuError` and `StepOutcome` to `fmu_from_struct`, and to the prelude.
- [x] Changed the `do_step` signature, and propagated the result in the generated `DoStep`
  functions. The time is moved to the end of the step for both `Continue` and `Terminate`.
- [x] Added (not in the original plan): after `Terminate`, further `DoStep` calls give `Error`
  without calling the model, until `Reset`. Both standards expect the importer to stop the
  simulation at this point.
- [x] `exit_initialization_mode` returns a `Result` as well. An error gives `Error` from
  `ExitInitializationMode`.
- [x] Updated the spring example (the "model not initialized" panic is now an error), the README
  and the CHANGELOG.

### Tests

Status: done. 24 tests for FMI 2 and 26 for FMI 3, run by `cargo test --workspace`. Checked that
they catch regressions by temporarily reintroducing the missing `fmi3DoStep` output writes and the
missing `nValues` check, which made 12 of the FMI 3 tests fail.

- [x] Added `test_fmus/fmi2` and `test_fmus/fmi3`, which are workspace members compiled as `rlib`.
  They share the test model (`test_fmus/shared/model.rs`, with the FMI version selected by a cargo
  feature) and the test helpers (`test_fmus/shared/helpers.rs`, which read value references and
  the guid / instantiation token from the embedded model description).
- [x] Test cases (both versions, unless noted):
  - The issue's sentinel test (FMI 3): the `fmi3DoStep` outputs are initialized to `true`/NaN in
    every test step, so all `DoStep` tests check that they are written.
  - `terminateSimulation` / `fmi2Discard` + `fmi2Terminated` when `do_step` returns `Terminate`,
    and `Error` for later steps.
  - `Error` when `do_step` returns an error or panics, and when `exit_initialization_mode` returns
    an error.
  - NULL instance, NULL output pointers (FMI 3), NULL arrays and NULL string values.
  - Wrong or NULL guid / instantiation token, wrong `fmuType` (FMI 2) and `eventModeUsed` (FMI 3).
  - `nValues` different from `nValueReferences` (FMI 3).
  - Wrong first communication point, gaps and steps back in time, non-positive step sizes, and
    steps past the stop time.
  - Reading the `time` variable, and that it can not be set (FMI 3).
  - Experiment values passed to `exit_initialization_mode`, and forgotten after `Reset`.
  - Start values, and getters and setters for all types.
  - Status functions (FMI 2).
- [x] `FmiStatus` now derives `Debug`, `Clone`, `Copy`, `PartialEq` and `Eq`, so that the tests
  can compare statuses.

## Not included

Inputs that can still be ignored, as the model description does not declare the corresponding
capability: `visible`, `noSetFMUStatePriorToCurrentPoint`, `requiredIntermediateVariables`,
`intermediateUpdate` and `earlyReturnAllowed`.

## Possible later work

- Logging: `loggingOn`, the logger callbacks and `SetDebugLogging`. Would also make it possible to
  show the error messages from `do_step`.
- `<DefaultExperiment>` in the model description, e.g., set with a struct attribute.
- `GetFMUState` / `SetFMUState`, which would make `Discard` meaningful.
