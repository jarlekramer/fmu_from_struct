# Logging

Target version: 0.4.0 (breaking changes are accepted)

## Background

The FMU never calls the logger callback from the importer. `fmi2SetDebugLogging` and
`fmi3SetDebugLogging` return `Ok` and do nothing. Every failure is therefore an `Error` status
without an explanation. This includes the errors returned by the model from `do_step` and
`exit_initialization_mode`, which 0.4.0 makes a central part of the API. Currently, the message
in the `FmuError` is dropped. A user who, for example, runs the `tabulated_value` example without
the CSV file only sees that `ExitInitializationMode` failed.

The goal of this plan is that every non-`Ok` status returned by the FMU comes with a message
through the logger, as the standard requires, and that the importer can control the logging with
`loggingOn` and `SetDebugLogging`.

References used for this plan:
- FMI 2.0.5 specification (PDF), sections 2.1.3 (status), 2.1.5 (`fmi2Instantiate`, the
  callback functions and `fmi2SetDebugLogging`) and 2.2.4 (`LogCategories`)
- FMI 3.0.2 specification, <https://fmi-standard.org/docs/3.0.2/>, sections 2.2.1, 2.2.4, 2.3.1
  and 2.4.5

### Summary of the standard on logging

**The callback.**
- FMI 2: `logger(componentEnvironment, instanceName, status, category, message, ...)`, which is
  part of `fmi2CallbackFunctions`. The message "is provided in the same way and with the same
  format control as in function "printf" from the C standard library". In other words, the
  callback is variadic, and `%` in the message is interpreted as a format specifier.
- FMI 3: `logMessage(instanceEnvironment, status, category, message)`, which is a separate argument
  to `fmi3InstantiateCoSimulation`. It is not variadic, has no format control, and does not include
  the instance name.
- In both versions, variables can be referenced in a message with `#<Type><ValueReference>#`
  (FMI 2) or `#<ValueReference>#` (FMI 3). "If the character `#` shall be included in the
  message, it has to be prefixed with `#`." A `#` from a user message must therefore be escaped as
  `##`.
- In both versions: "If the FMU does not define any log categories, `category` must be `NULL`."
  Otherwise, the category must be one of the `<LogCategories>` in the model description.
- In both versions, the message "may contain line-breaks (`\n`), but should not have a trailing
  line break", and the strings "may be deallocated by the FMU directly after function `logger`
  returns".
- FMI 2: "In the unlikely case that fmi2Component is also needed in the logger, it has to be
  passed via argument componentEnvironment. Argument componentEnvironment may be a null pointer."
  The `functions` struct pointer itself "[is] only valid during the extent of the call", so the
  function pointers and `componentEnvironment` must be copied.
- FMI 3 (2.2.1): "`fmi3LogMessageCallback` [...] must not call back into the FMU".

**When to log.**
- FMI 3 (2.3.1): "If a function does not return `fmi3OK`, it must provide the reason by calling
  `logMessage` at least once with this status."
- FMI 3 (2.2.4), for `Warning`, `Discard`, `Error` and `Fatal`: "Function `logMessage` should be
  called by the FMU with further information before returning this status, respecting the current
  logging settings."
- FMI 2 (2.1.3), for `Warning`, `Error` and `Fatal`: "Function "logger" was called in the FMU [...]
  and it is expected that this function has shown the prepared information message to the user."
  For `Discard`, the message is only expected to be shown "if the FMU was called in debug mode
  (loggingOn = fmi2True)".
- Instantiation failures. FMI 2: "If a null pointer is returned, then instantiation failed. In that
  case, "functions->logger" is called with detailed information about the reason." FMI 3: "the FMU
  must call `logMessage` with detailed information about the reason."
- FMI 3 (2.2.1): "If some resource is required by the FMU but is not available, the FMU must log
  what resource failed and return with error." This applies to the missing CSV file case.

**Turning logging on and off.**
- FMI 3, `loggingOn` in `fmi3InstantiateCoSimulation`: "If `loggingOn = fmi3False`, then any
  logging is disabled and the `logMessage` callback function must not be called by the FMU. If
  `loggingOn = fmi3True`, then all `<LogCategories>` are enabled."
- FMI 2, `loggingOn` in `fmi2Instantiate`: "If loggingOn = fmi2True, debug logging is enabled. If
  loggingOn = fmi2False, debug logging is disabled. [...] Which LogCategories the FMU sets is
  unspecified." And: "logger should only be called for log categories that were enabled by a call
  to fmi2SetDebugLogging (see below) or via "loggingOn = fmi2True" in fmi2Instantiate."
- `SetDebugLogging(instance, loggingOn, nCategories, categories)`, both versions: enables or
  disables the listed categories. "If nCategories == 0, loggingOn applies to all log categories".
  FMI 3: "The FMU must call the `logMessage` callback function only for `categories` which are
  turned on by this function". And "the value of `categories` must be `NULL`" when `nCategories`
  is 0. The importer "must only use values specified in the `modelDescription.xml`". The standard
  does not say what the FMU should do with unknown names.
- FMI 3: "if `logMessage = NULL`, calls to `fmi3SetDebugLogging` result in undefined behavior of
  the FMU". This is the importer's problem. The FMU should treat a NULL callback as "no logging".

**Log categories.** The standard names include `logStatusWarning`, `logStatusDiscard`,
`logStatusError` and `logStatusFatal` ("Log messages when returning fmi3Error status from any
function", and so on), and `logEvents` and `logAll` (FMI 2). FMI 3: "If an FMU supports one of
these log categories, then an element `<Category>` with this `name` must be added to
`<LogCategories>`." The `<Category>` element has a `name` and an optional `description`.

## Decisions

Proposed. To be confirmed before implementation.

- **Respect `loggingOn` strictly, in both versions.** If `loggingOn` is false, nothing is logged
  until the importer enables categories with `SetDebugLogging`. This also applies to instantiation
  failures. FMI 3 says "must not be called", which is stronger than the requirement to log the
  reason. FMI 2 says the logger "should only be called" for enabled categories.
  - Consequence: users only see the messages if the importer turns on debug logging (e.g., in
    FMPy, `simulate_fmu(..., debug_logging=True)`, which was checked in step 3). This must be documented in the
    README, and the example `test_run.py` scripts should turn it on.
  - Alternative: always log `Error` messages, and only let `loggingOn` control the other
    categories. This is friendlier, and arguably allowed by the FMI 2 wording ("Which LogCategories
    the FMU sets is unspecified"), but it breaks the FMI 3 "must not" rule.
- **Log categories:** `logStatusDiscard` and `logStatusError`. These are the only non-`Ok`
  statuses that the FMU returns. `logStatusWarning` and `logStatusFatal` are not declared until
  they are used, as the FMI 3 text implies that a declared category is supported. All categories
  are listed in `<LogCategories>` with a short description. This changes the guid /
  instantiation token of every FMU, which is fine.
- **Only messages from the FMU itself and from the model's errors.** This plan does not include an
  API that lets the model log its own information messages (see "Possible later work"). The
  messages are:
  - The reason for every `Error` and `Discard` returned by a generated or unimplemented function,
    e.g., "fmi2DoStep: the step starts at 0.9, but the current time of the FMU is 1.0".
  - The `FmuError` from `do_step` and `exit_initialization_mode`, including the chain from
    `Error::source()`.
  - The message from a caught panic, if the payload is a `&str` or `String`.
  - FMI 2: an `Ok`-level message is not needed when the model asks to terminate. The `Discard`
    from `fmi2DoStep` is logged under `logStatusDiscard`, with the time. In FMI 3, termination
    returns `Ok`, so nothing is required. It is not logged, to keep the categories minimal.
- **FMI 2 format strings:** the message is passed as the format string, with `%` escaped as `%%`,
  and no variadic arguments. The Rust type of the callback is changed to a C-variadic function
  pointer (`unsafe extern "C" fn(..., message: *const c_char, ...)`). Calling a C-variadic
  function through its correct type is supported on stable Rust. This matches the C declaration,
  so the call is well defined on all platforms, including aarch64 macOS, where variadic and
  fixed arguments are passed differently.
- **Escaping:** `#` becomes `##` in both versions. Interior NUL bytes are replaced with `U+FFFD`, so
  that a message is never dropped. A trailing line break is removed.
- **Instance name:** passed as the `instanceName` argument in FMI 2. In FMI 3, it is not added to
  the message, as the importer identifies the instance through `instanceEnvironment`.
- **Where the logger lives:** in a new `Logger` struct (hidden from the docs) in
  `fmu_from_struct/src/logger.rs`, stored as the *first* field of `FmuInstance`, which becomes
  `#[repr(C)]`. The functions in `unimplemented_functions` do not know the user type, but they can
  then cast the instance pointer to `*const Logger` to log why they return `Error`. The
  alternative would be to move all unimplemented functions into the derive macro, which is much
  more generated code.
- **Unknown categories in `SetDebugLogging`:** return `Error`, and log it if `logStatusError` is
  enabled. NULL `categories` with `nCategories > 0` also gives `Error`. NULL `categories` is
  accepted when `nCategories = 0`, in both versions.
- **A NULL instance pointer** can not be logged, as the callback is stored in the instance. It
  still just returns `Error`.

Open question: should the error message from the model also be prefixed with the function and
time, e.g., "do_step failed at time 1.5: file not found"? Proposed: yes, as the user error alone
often lacks context.

## Plan

### Step 1: The `Logger` type

Status: done. 12 new unit tests in `fmu_from_struct` (logger and `FmuInstance` layout).
`cargo test --workspace` and `cargo clippy --workspace --all-targets` pass. The generated code
passes `Logger::default()`, which never logs, to `FmuInstance::new` until step 3.

Notes:
- `Logger::error` and `Logger::discard` are `#[must_use]`, so that a status that is not returned to
  the importer gives a warning.
- The names and descriptions of the categories are also needed by the derive macro for the model
  description (step 2), which can not depend on `fmu_from_struct`. They are therefore repeated
  there. A test in the test crates must check that they match `LogCategory::ALL`.

- [x] Change `fmi2CallbackLogger` to the C-variadic signature.
- [x] Add `fmu_from_struct/src/logger.rs` with:
  - `LogCategory` (`StatusDiscard`, `StatusError`), with the FMI names and descriptions, and a
    list of all categories for the model description.
  - `Logger`, with the callback (an enum of the FMI 2 and FMI 3 callbacks, or none), the
    environment pointer, the instance name as a `CString` (FMI 2), and an enabled flag per
    category.
  - `Logger::from_fmi2_arguments(functions, instance_name, logging_on)` and
    `Logger::from_fmi3_arguments(log_message, instance_environment, logging_on)`. They copy
    everything they need, as the arguments are only valid during the call.
  - `Logger::log(status, category, message)`, which does nothing if the category is disabled or
    the callback is NULL. It escapes the message, and calls the callback.
  - Convenience functions that log and return the status, so that the generated code can write
    `return fmu_instance.logger.error(format_args!(...))`. The message is only formatted if the
    category is enabled.
  - `Logger::set_debug_logging(logging_on, categories)`.
  - A function that formats an `FmuError` with its source chain, and one that gets the message
    from a panic payload.
- [x] Make `FmuInstance` `#[repr(C)]` with `logger` as the first field, and add a hidden, unsafe
  `logger_from_instance_ptr(ptr) -> Option<&Logger>` helper for the unimplemented functions.
- [x] Unit tests: escaping (`#`, `%` for FMI 2 only, NUL, trailing newline), filtering by
  `loggingOn` and `set_debug_logging` (including `nCategories = 0` and unknown names), error
  chains and panic payloads.

### Step 2: Model description

Status: done. A unit test in the derive crate checks the position of the element, and a test in
each test crate checks that the categories in the model description are the same as
`LogCategory::ALL`. `cargo test --workspace` and `cargo clippy --workspace --all-targets` pass.

- [x] Write `<LogCategories>` with one `<Category name="..." description="..."/>` per
  `LogCategory`. In both versions, it goes after the interface type (`<CoSimulation>`),
  `<UnitDefinitions>` and `<TypeDefinitions>`, and before `<DefaultExperiment>` and
  `<ModelVariables>`. This is the order in FMI 3.0.2, Table 11 in section 2.4.1, where "The FMI
  schema is based on ordered lists in a sequence". FMI 2 uses the same order. The model
  description has neither units, type definitions nor a default experiment yet, so the element
  comes directly after `<CoSimulation>`.
- [x] Check with FMPy's `validate_fmu` for both versions. The spring example, packaged for FMI 2
  and FMI 3 with `cargo-fmu-from-struct`, gives no problems with FMPy 0.3.31 (which also validates
  against the XML schema), and FMPy reads both categories.

### Step 3: Instantiation and `SetDebugLogging`

Status: done. New tests in both test crates (6 for FMI 2 and 6 for FMI 3), with a recording logger
in `test_fmus/shared/helpers.rs` (the planned test helper, see "Tests"). `cargo test --workspace`
and `cargo clippy --workspace --all-targets` pass, and the spring example passes clippy for both
FMI versions. Also checked with FMPy 0.3.31, with the spring example packaged for FMI 2 and FMI 3:
a normal run with `debug_logging=True` works, and an FMU with a wrong guid / instantiation token in
the model description prints the message when `debug_logging=True`, and nothing when it is false.

- [x] `fmi2Instantiate` / `fmi3InstantiateCoSimulation`: create the `Logger` first, before the
  argument checks, and log the reason for every NULL return: wrong `fmuType`, `eventModeUsed`, NULL
  or wrong guid / instantiation token (with the expected and given values), and a panic in
  `Default`. The logger is then moved into the `FmuInstance`.
  - The model and the `InstanceInfo` are created in a `catch_unwind` of their own, instead of
    the shared `catch_panic` helper, which drops the panic payload. The logger stays outside the
    closure, so that it can log the panic.
- [x] Keep the logger on `Reset`, as it belongs to the instance and not to the simulation run.
  `Reset` only replaces the user struct and the simulation run, so nothing had to change. A test
  checks that the logging settings are kept.
- [x] Implement `fmi2SetDebugLogging` and `fmi3SetDebugLogging`, through
  `logger_from_instance_ptr`. They are moved to a new module, `fmu_from_struct/src/debug_logging.rs`,
  which is re-exported in the prelude in the same way as the unimplemented functions. A NULL
  instance gives `Error`.
- [x] Added to the shared test model: a private field whose `Default` panics when the test asks
  for it (with a thread-local flag, so that parallel tests are not affected).

### Step 4: Messages for the FMU's own errors

Status: done. The test instances in both test crates now always have a recording logger with
logging on, and the existing tests of every `Error` and `Discard` path check the exact message,
status and category (with `helpers::assert_logged`). New tests: NUL characters in strings, types
without variables (FMI 3), unimplemented functions, the other interface types (FMI 3) and a panic
in `Default` during `Reset`. 36 tests for FMI 2 and 41 for FMI 3. `cargo test --workspace` and
`cargo clippy --workspace --all-targets` pass, and the spring example passes clippy for both FMI
versions.

The expanded code was also checked with pedantic clippy as ordinary source, as in the commit that
made the generated code pass clippy, for both the spring example and the test model, and both FMI
versions. The only warnings are from `derive(Clone)`, `thread_local!` and the models' own code.
How (`cargo expand` is not installed): `RUSTC_BOOTSTRAP=1 cargo rustc --lib -- -Zunpretty=expanded`,
remove the `#[fmu_from_struct(...)]` helper attributes and inner doc comments, enable the unstable
features that the std macros expand to, and run `RUSTC_BOOTSTRAP=1 cargo clippy -- -W
clippy::pedantic` in a scratch crate.

- [x] Log the reason for every `Error` and `Discard` returned by the generated functions:
  - `DoStep`: terminated earlier, invalid step size, wrong start of the step (with both times),
    past the stop time, NULL output pointers (FMI 3). `is_valid_step` is replaced by
    `check_step`, which returns the reason as a `Result<(), String>`.
  - Getters and setters: unknown value reference, `nValues` mismatch (FMI 3), NULL arrays, NULL
    string values, strings with interior NUL, and setting `time` (FMI 3). The messages use the
    variable names, which the generated code knows. Setting `time` now has an arm of its own,
    instead of being an unknown value reference.
  - Getters and setters for a type without variables, which do not know the user struct, use
    `logger_from_instance_ptr` (e.g., "fmi3GetFloat32: the FMU has no Float32 variables").
  - FMI 2 status functions: the `Discard` for status kinds that are not provided, and `Error` for
    a NULL value.
  - `Reset`: a panic in `Default`. It has its own `catch_unwind` with the payload, and the old
    model is kept.
- [x] Unimplemented functions: log "`<function>` is not supported by fmu_from_struct" before
  returning `Error`, and "`<function>`: the FMU does not provide this status information" before
  returning `Discard` (`fmi2GetStatus`, `fmi2GetIntegerStatus` and `fmi2GetStringStatus`). They
  are now `unsafe extern "C"`, with a `# Safety` section. `Terminate` is unchanged, as it returns
  `OK`. `fmi3InstantiateModelExchange` and `fmi3InstantiateScheduledExecution` create a temporary
  `Logger` from their arguments to log why they return NULL, and stay safe functions, as they do
  not dereference pointers.

Not changed in this step, as they are part of step 5: the messages for the errors and panics from
`do_step` and `exit_initialization_mode`, and the `Discard` when the model asks to terminate in FMI
2. The comments in the generated code that say that these messages are dropped are still there.

### Step 5: Messages from the model

Status: done. The existing tests of errors and panics from the model now check the messages, and a
new test per FMI version covers a panic in `exit_initialization_mode`. The test model's
initialization error now has a source, to test the "Caused by:" lines. 37 tests for FMI 2 and 42
for FMI 3. `cargo test --workspace` and clippy pass, also for the expanded code with pedantic
clippy (as in step 4), and for the examples.

Checked with FMPy 0.3.31 and `debug_logging=True`: the `tabulated_value` example, packaged with an
empty resources folder, now gives "[ERROR] fmi2ExitInitializationMode: exit_initialization_mode
failed: Could not open ...\resources\value.csv: The system cannot find the file specified. (os
error 2)", where it previously only gave status 3. It runs as before with the CSV file.

- [x] `do_step` and `exit_initialization_mode`: log the `FmuError` (with its chain) or the panic
  message, under `logStatusError`. The messages have the FMI function as a prefix, and the time for
  `do_step` (decision 4), e.g., "fmi2DoStep: do_step failed at time 0.5: <error>" and
  "fmi3ExitInitializationMode: exit_initialization_mode panicked: <message>". The shared
  `catch_panic` helper in the derive crate is removed, as no function uses it any more.
- [x] FMI 2: log the `Discard` from a termination request under `logStatusDiscard`, with the time
  and a note that the values at the end of the step are valid. In FMI 3, the status is `OK`, and
  nothing is logged (a test checks this).
- [x] The comments in the generated code that said that the messages are dropped are updated.

### Step 6: Documentation and examples

Status: done. `cargo test --workspace`, `cargo clippy --workspace --all-targets` and `cargo doc`
pass. Both example scripts run with FMPy 0.3.31 (with a non-interactive matplotlib backend), and
`tabulated_value/test_run/test_run.py --missing-file` prints the message from the FMU.

- [x] README: the "Logging" row in the feature table is now ⚠️ (the reason for every status that
  is not `OK` is logged, but the model can not log its own messages), and the "Log categories" row
  is ✅. A new item in the rules list explains what is logged, that the importer must turn on
  logging, and how to do it in FMPy. The note on unsupported functions says that they log the
  reason.
- [x] Updated the doc comment of `FmuError`. The comments in the generated code and the module
  comment in `unimplemented_functions` were updated in steps 4 and 5.
- [x] Turned on logging in the `test_run.py` scripts of both examples
  (`instantiate(loggingOn=True)`, which uses the default FMPy logger that prints the messages).
  `tabulated_value` has a `--missing-file` option, which sets `file_name` to a file that does not
  exist and shows the message from `exit_initialization_mode`.
- [x] CHANGELOG: a new feature entry for logging. Breaking-changes entries for the new
  `<LogCategories>` (which changes the guid / instantiation token), `SetDebugLogging` returning
  `Error` for unknown categories, the variadic `fmi2CallbackLogger`, and the unimplemented
  functions that become `unsafe`. Removed "The message is not shown yet" from the `do_step` entry,
  and the part of the clippy entry that said that three unimplemented functions are no longer
  `unsafe`, which is no longer true.

### Tests

Status: done. The tests were added together with each step. 37 tests for FMI 2 and 42 for FMI 3,
and 12 new unit tests in `fmu_from_struct`.

- [x] Add a recording logger to `test_fmus/shared/helpers.rs`. The environment pointer points to a
  `Vec<(FmiStatus, String, String)>` (status, category, message), so that every test has its own
  log without global state.
  - FMI 3: an ordinary `extern "C"` function.
  - FMI 2: stable Rust can not *define* C-variadic functions. The test logger is therefore a
    non-variadic function with the five fixed arguments, cast to the variadic type. This is fine,
    as the FMU never passes variadic arguments. The test then checks that `%` was escaped as `%%`.
- [x] Test cases (both versions, unless noted):
  - Nothing is logged with `loggingOn = false`. Everything is logged with `loggingOn = true`.
  - `SetDebugLogging`: on and off for all categories (`nCategories = 0`), for one category, and an
    unknown category (`Error`).
  - Instantiation failures are logged, with a NULL instance as the result.
  - One message with the right status and category for every `Error` and `Discard` path that is
    already tested, so that the existing tests are extended rather than duplicated.
  - The model's error message and its source chain, and a panic message, from `do_step` and
    `exit_initialization_mode`.
  - Escaping of `#` and `%`, and that the instance name is passed in FMI 2.
  - A NULL callback with `loggingOn = true` does not crash.
  - An unimplemented function logs before it returns `Error`.

## Not included

- `logStatusWarning`, `logStatusFatal`, `logEvents` and `logAll`. They are not needed until the
  FMU returns `Warning` or `Fatal` or has events.
- The default panic hook still prints the panic to stderr. Replacing the hook would affect the
  whole process, which belongs to the importer.
- Variable references (`#r123#`) in the FMU's own messages. Plain variable names are used instead,
  as the generated code knows them.

## Possible later work

- Logging from the model, e.g., information and warning messages from `do_step`. This could be
  added without breaking changes as a backend for the `log` crate: the FMU sets a thread-local
  "current logger" during each FMI call, and `log::info!` etc. are forwarded to it, with
  user-defined categories. Another option is a logger handle in `InitializationContext` and a new
  argument to `do_step`, which would be breaking.
- User-defined log categories, declared with a struct attribute.
