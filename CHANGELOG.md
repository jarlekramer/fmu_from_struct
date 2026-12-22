# Change log fmu_from_struct

## 0.4.0 - Unreleased

### Breaking changes
- `fmi2Instantiate` and `fmi3InstantiateCoSimulation` now check their arguments, as the FMI standard requires, and return NULL (instantiation failed) if:
  - the `fmuGUID` (FMI 2) or `instantiationToken` (FMI 3) is NULL or does not match the one in the model description. This means that the model description and the library do not belong together. FMUs packaged with `cargo-fmu-from-struct` always contain matching ones.
  - FMI 2: `fmuType` is not `fmi2CoSimulation`, as model exchange is not supported.
  - FMI 3: `eventModeUsed` is true, as event mode is not supported.

### New features

### Bug fixes
- FMI 3: `fmi3DoStep` returned `Ok` without writing its output arguments (`eventHandlingNeeded`, `terminateSimulation`, `earlyReturn` and `lastSuccessfulTime`), so importers that do not initialize them could read uninitialized memory. The outputs are now always written: the flags are `false` (events, termination and early return are not supported yet), and `lastSuccessfulTime` is the end of the step, or the start of the step if it failed. NULL output pointers give `Error`.
- A NULL instance pointer gave undefined behaviour in all generated functions except `Reset` and `FreeInstance`. These functions (`DoStep`, `EnterInitializationMode`, `ExitInitializationMode` and all getters and setters) now return `Error` instead.
- FMI 3: the `nValues` argument of the getters and setters was ignored, so a too small value array from the importer was written or read past its end. They now return `Error` if `nValues` is not equal to `nValueReferences` (all variables are scalars).
- The getters and setters return `Error` if the value reference array or the value array is NULL, unless `nValueReferences` is 0.
- FMI 2: `fmi2Instantiate` took `fmuType` as a Rust enum, so an invalid value from the importer was undefined behaviour. It is now taken as an integer.

## 0.3.0 - 2026.11.01

### Breaking changes
- The generated `modelDescription.xml` is now written to `<target dir>/fmu/<crate_name>/modelDescription.xml` instead of the current working directory. Previously, the file ended up in the source folder, and for crates in a Cargo workspace it ended up in the workspace root rather than the crate folder. The target directory is taken from `CARGO_TARGET_DIR` if set, otherwise the default `target` folder is used. The file is meant for inspection. The model description is also embedded in the compiled library as an exported static, `FMU_FROM_STRUCT_EMBEDDED_MODEL_DESCRIPTION`, and `cargo-fmu-from-struct` packages that copy, so it always matches the library. Cargo does not recompile a crate that is up to date, so the file may be from a build with another profile or other features.
- The `package_fmu_after_build` tool is deprecated and replaced by `cargo-fmu-from-struct` (see below). Due to the new location of `modelDescription.xml`, it does not work with this version of the macro. A final release of `package_fmu_after_build` (0.1.1) prints a deprecation warning and has a deprecation notice in its README.

### New features
- The `guid` (FMI 2) / `instantiationToken` (FMI 3) in the model description is now a name-based UUID (version 5) computed from the content of the model description, instead of a random UUID generated on every compilation. It therefore only changes when the model changes. This makes it possible to check whether model descriptions from different builds (e.g., for different platforms) belong to the same model, which is needed for packaging binaries for several platforms in one FMU in the future.
- New cargo subcommand, `cargo-fmu-from-struct`, which builds the crate and packages the FMU in one step: `cargo install cargo-fmu-from-struct`, then `cargo fmu-from-struct --release`. Compared to `package_fmu_after_build`, it:
  - Passes all unknown arguments to `cargo build` (e.g., `--release`, `-p`, `--features`, `--target`, `--profile`).
  - Finds the compiled library from the cargo build output, instead of assuming that the crate folder has the same name as the crate and that the build is in `target/debug` or `target/release`. Workspaces and custom target directories therefore work.
  - Takes the model description from the compiled library rather than from the `modelDescription.xml` file, so that the packaged FMU never combines a library with a model description from a different build (e.g., after switching between debug and release, or between the `fmi2` and `fmi3` features in the spring example).
  - Writes the FMU to `<target dir>/fmu/<profile>/<ModelName>.fmu` by default, or to the path given with `-o/--output`.
  - Includes a resource folder in the FMU: the folder given with `--resources`, or the `resources` folder in the crate if it exists. Otherwise, an empty `resources` folder is added.
  - Supports Windows, Linux and macOS on x86, x86_64 and aarch64, including cross-compilation with `--target`.
  - Only includes the shared library in the `binaries` folder. The `.lib`, `.exp` and `.pdb` files on Windows are no longer included, as they are not used by FMU importers.
- The `start_value` attribute now also accepts plain literals, e.g., `fmu_from_struct(start_value = 1.0)`, `fmu_from_struct(start_value = -2)` or `fmu_from_struct(start_value = true)`, in addition to strings, e.g., `fmu_from_struct(start_value = "1.0")`. The 0.2.1 entry below already showed the literal form, but it was not supported until now.
- Panics in user code (`do_step`, `exit_initialization_mode`, `Default`) are now caught at the FFI boundary and turned into `FmiStatus::Error` (or a NULL instance from `Instantiate`) instead of aborting the importing process.

### Bug fixes
- FMI 2: `fmi2Instantiate` took `fmi2CallbackFunctions` by value instead of as a pointer, as the standard requires. This worked on Windows x64 by accident, but would corrupt the following arguments on, e.g., Linux x86-64.
- FMI 2: `fmi2Boolean` arguments (`visible`, `loggingOn`, `noSetFMUStatePriorToCurrentPoint`, and arguments in the unimplemented stub functions) were declared as Rust `bool` instead of `i32` (C `int`).
- FMI 2: The function pointers in `fmi2CallbackFunctions` are now `Option`s, as the importer is allowed to pass NULL for some of them (e.g., `stepFinished`).
- FMI 3: `fmi3GetBoolean`/`fmi3SetBoolean` used `i32` for the values, while `fmi3Boolean` is a C `bool` (one byte).
- FMI 3: The `logMessage` and `intermediateUpdate` callbacks in `fmi3InstantiateCoSimulation` are now `Option`s, since a NULL function pointer is undefined behaviour in Rust.
- FMI 3: String start values are now written as a `<Start value="..."/>` child element in the model description, as the standard requires, rather than as a `start` attribute.
- FMI 2: Integer (`i32`) variables were written with a `<Real>` element in the model description instead of `<Integer>`.
- Default start values were only defined for `f64`, `bool`, `i32` and `String`, so FMI 3 types such as `f32`, `i8` or `u64` without an explicit `start_value` failed at compile time. All supported types now have a default start value.
- Start values for `String` fields generated invalid code, as the string was inserted as Rust tokens rather than as a string literal.
- Start values are now XML-escaped when written to the model description.
- The resource path in `FmuInfo` was parsed wrongly on Linux: the FMI 2 URI `file:///home/...` became `home/...` and all `/` were replaced by `\`. The URI is now parsed properly (including `file://localhost/...`, `file:/...` and percent-encoded characters like `%20`). Backslashes are only used on Windows. For FMI 3, the resource path is a plain path and is used as is. A NULL resource path gives an empty path rather than undefined behaviour.
- An unknown value reference in a getter or setter now returns `FmiStatus::Error` instead of panicking across the FFI boundary.
- The string getter leaked the memory of every returned string. The strings are now owned by the FMU instance and freed on the next call to the string getter, or when the instance is freed. To make this possible, the instance pointer now points to an internal wrapper, `FmuInstance`, around the user struct. This does not change anything for users of the macro.
- The string getter returns `FmiStatus::Error` for strings with interior NULL bytes instead of panicking, and the string setter returns `FmiStatus::Error` for NULL pointers.
- The model description did not set `canHandleVariableCommunicationStepSize`, which defaults to false in both FMI 2 and FMI 3. Importers could therefore refuse to change the step size during a simulation, even though `do_step` accepts any step size. It is now set to `true`.
- The FMI 2 model exchange functions (`fmi2EnterEventMode`, `fmi2NewDiscreteStates`, `fmi2EnterContinuousTimeMode`, `fmi2CompletedIntegratorStep`, `fmi2SetTime`, `fmi2SetContinuousStates`, `fmi2GetDerivatives`, `fmi2GetEventIndicators`, `fmi2GetContinuousStates` and `fmi2GetNominalsOfContinuousStates`) were missing entirely, unlike the FMI 3 versions. They are now added as unimplemented functions that return `Error`, together with the `fmi2EventInfo` type, so importers that load every function in the standard can load the FMU.
- `fmi2SetDebugLogging` and `fmi3SetDebugLogging` returned `Error`, which can make importers that call them when logging is enabled fail to set up the FMU. They now return `Ok` (the request is ignored, as logging is not supported yet).
- Fixed the signatures of several functions that are not implemented yet, so they match the FMI standard: `fmi2GetDirectionalDerivative` (missing argument), `fmi2DeSerializeFMUstate` (wrong argument order), `fmi2FreeFMUstate`, `fmi3GetBinary`/`fmi3SetBinary` (wrong order / missing `valueSizes`), `fmi3GetClock`/`fmi3SetClock` (missing `nValueReferences`), `fmi3GetIntervalFraction` (wrong argument types) and `fmi3GetOutputDerivatives` (`orders` is `i32`). The callbacks in `fmi3InstantiateModelExchange` and `fmi3InstantiateScheduledExecution` are now `Option`s. These functions all ignore their arguments and return an error, so this has no effect yet, but it removes traps for when they are implemented.
- `fmu_from_struct` depended on the `fmu_from_struct_derive` version on crates.io, even inside this repository. Local changes to the derive macro were therefore not used when building the examples. It now uses a path dependency, with the version kept for publishing.

## 0.2.1 - 2025.11.16
- Reorganized the attributes in the derive macro to be in a "fmu_from_struct" group. Every attribute now has be wrapped using this group. As an example, the attribute `parameter` has been changed to `fmu_from_struct(parameter)`. The point of this is to avoid potential naming conflicts with other macros.
- Added the possibility of using start values for the FMI variables. This can be set by using the following attribute over a field (in this case, setting the start value for a float): `fmu_from_struct(start_value = 42.0)`. The start value needs to be set directly in the attribute text, rather than specifying a function like it is done in, e.g., the serde crate. This is not an ideal solution, but it was chosen for now as the start value is needed when writing the model description file. As far as I can see right now, using functions to set the start value would require custom build scripts for every struct that is turned into an FMU. Need to think about this further in the future...  