use crate::fmi_types::fmi3::*;
use crate::fmi_types::common::*;

use std::ffi;

use crate::{LogCategory, Logger};

// ------------------------------- Model management ------------------------------------------------
/// Not supported. Logs the reason, and returns NULL, which means that the instantiation failed.
#[no_mangle]
#[allow(non_snake_case)]
pub extern "C" fn fmi3InstantiateModelExchange(
    _instanceName: *const ffi::c_char,
    _instantiationToken: *const ffi::c_char,
    _resourcePath: *const ffi::c_char,
    _visible: bool,
    loggingOn: bool,
    instanceEnvironment: *mut ffi::c_void,
    logMessage: Option<fmi3LogMessageCallback>,
) -> *mut ffi::c_void {
    // The instance is never created, but the reason is logged, as the standard requires
    Logger::from_fmi3_arguments(logMessage, instanceEnvironment, loggingOn).log(
        LogCategory::StatusError,
        format_args!("fmi3InstantiateModelExchange: model exchange is not supported by fmu_from_struct, only co-simulation"),
    );

    std::ptr::null_mut()
}

/// Not supported. Logs the reason, and returns NULL, which means that the instantiation failed.
#[no_mangle]
#[allow(non_snake_case)]
pub extern "C" fn fmi3InstantiateScheduledExecution(
    _instanceName: *const ffi::c_char,
    _instantiationToken: *const ffi::c_char,
    _resourcePath: *const ffi::c_char,
    _visible: bool,
    loggingOn: bool,
    instanceEnvironment: *mut ffi::c_void,
    logMessage: Option<fmi3LogMessageCallback>,
    _clockUpdate: Option<fmi3ClockUpdateCallback>,
    _lockPreemption: Option<fmi3LockPreemptionCallback>,
    _unlockPreemption: Option<fmi3UnlockPreemptionCallback>,
) -> *mut ffi::c_void {
    // The instance is never created, but the reason is logged, as the standard requires
    Logger::from_fmi3_arguments(logMessage, instanceEnvironment, loggingOn).log(
        LogCategory::StatusError,
        format_args!("fmi3InstantiateScheduledExecution: scheduled execution is not supported by fmu_from_struct, only co-simulation"),
    );

    std::ptr::null_mut()
}

/// Not supported. Logs the reason, and returns `Error`.
///
/// # Safety
///
/// The instance pointer must be NULL or come from the instantiate function of this FMU, and not be
/// freed.
#[no_mangle]
#[allow(non_snake_case)]
pub unsafe extern "C" fn fmi3EnterEventMode(instance: *mut ffi::c_void) -> FmiStatus {
    unsafe { super::unsupported(instance, "fmi3EnterEventMode") }
}

#[no_mangle]
#[allow(non_snake_case)]
pub extern "C" fn fmi3Terminate(_instance: *mut ffi::c_void) -> FmiStatus {
    FmiStatus::Ok
}

/// Not supported. Logs the reason, and returns `Error`.
///
/// # Safety
///
/// The instance pointer must be NULL or come from the instantiate function of this FMU, and not be
/// freed.
#[no_mangle]
#[allow(non_snake_case)]
pub unsafe extern "C" fn fmi3EnterConfigurationMode(instance: *mut ffi::c_void) -> FmiStatus {
    unsafe { super::unsupported(instance, "fmi3EnterConfigurationMode") }
}

/// Not supported. Logs the reason, and returns `Error`.
///
/// # Safety
///
/// The instance pointer must be NULL or come from the instantiate function of this FMU, and not be
/// freed.
#[no_mangle]
#[allow(non_snake_case)]
pub unsafe extern "C" fn fmi3ExitConfigurationMode(instance: *mut ffi::c_void) -> FmiStatus {
    unsafe { super::unsupported(instance, "fmi3ExitConfigurationMode") }
}

// ------------------------------- Co-simulation ---------------------------------------------------
/// Not supported. Logs the reason, and returns `Error`.
///
/// # Safety
///
/// The instance pointer must be NULL or come from the instantiate function of this FMU, and not be
/// freed.
#[no_mangle]
#[allow(non_snake_case)]
pub unsafe extern "C" fn fmi3EnterStepMode(instance: *mut ffi::c_void) -> FmiStatus {
    unsafe { super::unsupported(instance, "fmi3EnterStepMode") }
}

/// Not supported. Logs the reason, and returns `Error`.
///
/// # Safety
///
/// The instance pointer must be NULL or come from the instantiate function of this FMU, and not be
/// freed.
#[no_mangle]
#[allow(non_snake_case)]
pub unsafe extern "C" fn fmi3GetOutputDerivatives(
    instance: *mut ffi::c_void,
    _valueReferences: *const u32,
    _nValueReferences: usize,
    _orders: *const i32,
    _values: *mut f64,
    _nValues: usize,
) -> FmiStatus {
    unsafe { super::unsupported(instance, "fmi3GetOutputDerivatives") }
}

/// Not supported. Logs the reason, and returns `Error`.
///
/// # Safety
///
/// The instance pointer must be NULL or come from the instantiate function of this FMU, and not be
/// freed.
#[no_mangle]
#[allow(non_snake_case)]
pub unsafe extern "C" fn fmi3ActivateModelPartition(
    instance: *mut ffi::c_void,
    _clockReference: u32,
    _activationTime: f64,
) -> FmiStatus {
    unsafe { super::unsupported(instance, "fmi3ActivateModelPartition") }
}

// --------------------------- Model Exchange ------------------------------------------------------
/// Not supported. Logs the reason, and returns `Error`.
///
/// # Safety
///
/// The instance pointer must be NULL or come from the instantiate function of this FMU, and not be
/// freed.
#[no_mangle]
#[allow(non_snake_case)]
pub unsafe extern "C" fn fmi3EnterContinuousTimeMode(instance: *mut ffi::c_void) -> FmiStatus {
    unsafe { super::unsupported(instance, "fmi3EnterContinuousTimeMode") }
}

/// Not supported. Logs the reason, and returns `Error`.
///
/// # Safety
///
/// The instance pointer must be NULL or come from the instantiate function of this FMU, and not be
/// freed.
#[no_mangle]
#[allow(non_snake_case)]
pub unsafe extern "C" fn fmi3CompletedIntegratorStep(
    instance: *mut ffi::c_void,
    _noSetFMUStatePriorToCurrentPoint: bool,
    _enterEventMode: *mut bool,
    _terminateSimulation: *mut bool,
) -> FmiStatus {
    unsafe { super::unsupported(instance, "fmi3CompletedIntegratorStep") }
}

/// Not supported. Logs the reason, and returns `Error`.
///
/// # Safety
///
/// The instance pointer must be NULL or come from the instantiate function of this FMU, and not be
/// freed.
#[no_mangle]
#[allow(non_snake_case)]
pub unsafe extern "C" fn fmi3SetTime(
    instance: *mut ffi::c_void,
    _time: f64,
) -> FmiStatus {
    unsafe { super::unsupported(instance, "fmi3SetTime") }
}

/// Not supported. Logs the reason, and returns `Error`.
///
/// # Safety
///
/// The instance pointer must be NULL or come from the instantiate function of this FMU, and not be
/// freed.
#[no_mangle]
#[allow(non_snake_case)]
pub unsafe extern "C" fn fmi3SetContinuousStates(
    instance: *mut ffi::c_void,
    _continousStates: *const f64,
    _nContinuousStates: usize,
) -> FmiStatus {
    unsafe { super::unsupported(instance, "fmi3SetContinuousStates") }
}

/// Not supported. Logs the reason, and returns `Error`.
///
/// # Safety
///
/// The instance pointer must be NULL or come from the instantiate function of this FMU, and not be
/// freed.
#[no_mangle]
#[allow(non_snake_case)]
pub unsafe extern "C" fn fmi3GetContinuousStateDerivatives(
    instance: *mut ffi::c_void,
    _derivatives: *mut f64,
    _nContinuousStates: usize,
) -> FmiStatus {
    unsafe { super::unsupported(instance, "fmi3GetContinuousStateDerivatives") }
}

/// Not supported. Logs the reason, and returns `Error`.
///
/// # Safety
///
/// The instance pointer must be NULL or come from the instantiate function of this FMU, and not be
/// freed.
#[no_mangle]
#[allow(non_snake_case)]
pub unsafe extern "C" fn fmi3GetEventIndicators(
    instance: *mut ffi::c_void,
    _eventIndicators: *mut f64,
    _nEventIndicators: usize,
) -> FmiStatus {
    unsafe { super::unsupported(instance, "fmi3GetEventIndicators") }
}

/// Not supported. Logs the reason, and returns `Error`.
///
/// # Safety
///
/// The instance pointer must be NULL or come from the instantiate function of this FMU, and not be
/// freed.
#[no_mangle]
#[allow(non_snake_case)]
pub unsafe extern "C" fn fmi3GetContinuousStates(
    instance: *mut ffi::c_void,
    _continousStates: *mut f64,
    _nContinuousStates: usize,
) -> FmiStatus {
    unsafe { super::unsupported(instance, "fmi3GetContinuousStates") }
}

/// Not supported. Logs the reason, and returns `Error`.
///
/// # Safety
///
/// The instance pointer must be NULL or come from the instantiate function of this FMU, and not be
/// freed.
#[no_mangle]
#[allow(non_snake_case)]
pub unsafe extern "C" fn fmi3GetNominalsOfContinuousStates(
    instance: *mut ffi::c_void,
    _nominals: *mut f64,
    _nContinuousStates: usize,
) -> FmiStatus {
    unsafe { super::unsupported(instance, "fmi3GetNominalsOfContinuousStates") }
}

/// Not supported. Logs the reason, and returns `Error`.
///
/// # Safety
///
/// The instance pointer must be NULL or come from the instantiate function of this FMU, and not be
/// freed.
#[no_mangle]
#[allow(non_snake_case)]
pub unsafe extern "C" fn fmi3GetNumberOfEventIndicators(
    instance: *mut ffi::c_void,
    _nEventIndicators: *mut usize,
) -> FmiStatus {
    unsafe { super::unsupported(instance, "fmi3GetNumberOfEventIndicators") }
}

/// Not supported. Logs the reason, and returns `Error`.
///
/// # Safety
///
/// The instance pointer must be NULL or come from the instantiate function of this FMU, and not be
/// freed.
#[no_mangle]
#[allow(non_snake_case)]
pub unsafe extern "C" fn fmi3GetNumberOfContinuousStates(
    instance: *mut ffi::c_void,
    _nContinuousStates: *mut usize,
) -> FmiStatus {
    unsafe { super::unsupported(instance, "fmi3GetNumberOfContinuousStates") }
}

// --------------------------- Discrete states -----------------------------------------------------
/// Not supported. Logs the reason, and returns `Error`.
///
/// # Safety
///
/// The instance pointer must be NULL or come from the instantiate function of this FMU, and not be
/// freed.
#[no_mangle]
#[allow(non_snake_case)]
pub unsafe extern "C" fn fmi3EvaluateDiscreteStates(
    instance: *mut ffi::c_void,
) -> FmiStatus {
    unsafe { super::unsupported(instance, "fmi3EvaluateDiscreteStates") }
}

/// Not supported. Logs the reason, and returns `Error`.
///
/// # Safety
///
/// The instance pointer must be NULL or come from the instantiate function of this FMU, and not be
/// freed.
#[no_mangle]
#[allow(non_snake_case)]
pub unsafe extern "C" fn fmi3UpdateDiscreteStates(
    instance: *mut ffi::c_void,
    _discreteStatesNeedUpdate: *mut bool,
    _terminateSimulation: *mut bool,
    _nominalsOfContinuousStatesChanged: *mut bool,
    _valuesOfContinuousStatesChanged: *mut bool,
    _nextEventTimeDefined: *mut bool,
    _nextEventTime: *mut f64,
) -> FmiStatus {
    unsafe { super::unsupported(instance, "fmi3UpdateDiscreteStates") }
}

// -------------------------- Set and get ----------------------------------------------------------
/// Not supported. Logs the reason, and returns `Error`.
///
/// # Safety
///
/// The instance pointer must be NULL or come from the instantiate function of this FMU, and not be
/// freed.
#[no_mangle]
#[allow(non_snake_case)]
pub unsafe extern "C" fn fmi3GetBinary(
    instance: *mut ffi::c_void,
    _valueReferences: *const u32,
    _nValueReferences: usize,
    _valueSizes: *mut usize,
    _values: *mut *const u8,
    _nValues: usize,
) -> FmiStatus {
    unsafe { super::unsupported(instance, "fmi3GetBinary") }
}

/// Not supported. Logs the reason, and returns `Error`.
///
/// # Safety
///
/// The instance pointer must be NULL or come from the instantiate function of this FMU, and not be
/// freed.
#[no_mangle]
#[allow(non_snake_case)]
pub unsafe extern "C" fn fmi3GetClock(
    instance: *mut ffi::c_void,
    _valueReferences: *const u32,
    _nValueReferences: usize,
    _values: *mut bool,
) -> FmiStatus {
    unsafe { super::unsupported(instance, "fmi3GetClock") }
}

/// Not supported. Logs the reason, and returns `Error`.
///
/// # Safety
///
/// The instance pointer must be NULL or come from the instantiate function of this FMU, and not be
/// freed.
#[no_mangle]
#[allow(non_snake_case)]
pub unsafe extern "C" fn fmi3GetNumberOfVariableDependencies(
    instance: *mut ffi::c_void,
    _valueReference: u32,
    _nDependencies: *mut usize,
) -> FmiStatus {
    unsafe { super::unsupported(instance, "fmi3GetNumberOfVariableDependencies") }
}

/// Not supported. Logs the reason, and returns `Error`.
///
/// # Safety
///
/// The instance pointer must be NULL or come from the instantiate function of this FMU, and not be
/// freed.
#[no_mangle]
#[allow(non_snake_case)]
pub unsafe extern "C" fn fmi3GetVariableDependencies(
    instance: *mut ffi::c_void,
    _dependent: u32,
    _elementIndicesOfDependent: *mut usize,
    _independents: *mut u32,
    _elementIndicesOfIndependents: *mut usize,
    _dependencyKinds: *mut fmi3DependencyKind,
    _nDependencies: usize,
) -> FmiStatus {
    unsafe { super::unsupported(instance, "fmi3GetVariableDependencies") }
}

/// Not supported. Logs the reason, and returns `Error`.
///
/// # Safety
///
/// The instance pointer must be NULL or come from the instantiate function of this FMU, and not be
/// freed.
#[no_mangle]
#[allow(non_snake_case)]
pub unsafe extern "C" fn fmi3GetDirectionalDerivative(
    instance: *mut ffi::c_void,
    _unknowns: *const u32,
    _nUnknowns: usize,
    _knowns: *const u32,
    _nKnowns: usize,
    _seed: *const f64,
    _nSeed: usize,
    _sensitivity: *mut f64,
    _nSensitivity: usize,
) -> FmiStatus {
    unsafe { super::unsupported(instance, "fmi3GetDirectionalDerivative") }
}

/// Not supported. Logs the reason, and returns `Error`.
///
/// # Safety
///
/// The instance pointer must be NULL or come from the instantiate function of this FMU, and not be
/// freed.
#[no_mangle]
#[allow(non_snake_case)]
pub unsafe extern "C" fn fmi3GetAdjointDerivative(
    instance: *mut ffi::c_void,
    _unknowns: *const u32,
    _nUnknowns: usize,
    _knowns: *const u32,
    _nKnowns: usize,
    _seed: *const f64,
    _nSeed: usize,
    _sensitivity: *mut f64,
    _nSensitivity: usize,
) -> FmiStatus {
    unsafe { super::unsupported(instance, "fmi3GetAdjointDerivative") }
}

/// Not supported. Logs the reason, and returns `Error`.
///
/// # Safety
///
/// The instance pointer must be NULL or come from the instantiate function of this FMU, and not be
/// freed.
#[no_mangle]
#[allow(non_snake_case)]
pub unsafe extern "C" fn fmi3GetIntervalDecimal(
    instance: *mut ffi::c_void,
    _valueReferences: *const u32,
    _nValueReferences: usize,
    _interval: *mut f64,
    _qualifiers: *mut fmi3IntervalQualifier
) -> FmiStatus {
    unsafe { super::unsupported(instance, "fmi3GetIntervalDecimal") }
}

/// Not supported. Logs the reason, and returns `Error`.
///
/// # Safety
///
/// The instance pointer must be NULL or come from the instantiate function of this FMU, and not be
/// freed.
#[no_mangle]
#[allow(non_snake_case)]
pub unsafe extern "C" fn fmi3GetIntervalFraction(
    instance: *mut ffi::c_void,
    _valueReferences: *const u32,
    _nValueReferences: usize,
    _counters: *mut u64,
    _resolutions: *mut u64,
    _qualifiers: *mut fmi3IntervalQualifier
) -> FmiStatus {
    unsafe { super::unsupported(instance, "fmi3GetIntervalFraction") }
}


/// Not supported. Logs the reason, and returns `Error`.
///
/// # Safety
///
/// The instance pointer must be NULL or come from the instantiate function of this FMU, and not be
/// freed.
#[no_mangle]
#[allow(non_snake_case)]
pub unsafe extern "C" fn fmi3GetShiftDecimal(
    instance: *mut ffi::c_void,
    _valueReferences: *const u32,
    _nValueReferences: usize,
    _shifts: *mut f64,
) -> FmiStatus {
    unsafe { super::unsupported(instance, "fmi3GetShiftDecimal") }
}

/// Not supported. Logs the reason, and returns `Error`.
///
/// # Safety
///
/// The instance pointer must be NULL or come from the instantiate function of this FMU, and not be
/// freed.
#[no_mangle]
#[allow(non_snake_case)]
pub unsafe extern "C" fn fmi3GetShiftFraction(
    instance: *mut ffi::c_void,
    _valueReferences: *const u32,
    _nValueReferences: usize,
    _shiftCounters: *mut u64,
    _resolutions: *mut u64
) -> FmiStatus {
    unsafe { super::unsupported(instance, "fmi3GetShiftFraction") }
}

/// Not supported. Logs the reason, and returns `Error`.
///
/// # Safety
///
/// The instance pointer must be NULL or come from the instantiate function of this FMU, and not be
/// freed.
#[no_mangle]
#[allow(non_snake_case)]
pub unsafe extern "C" fn fmi3SetBinary(
    instance: *mut ffi::c_void,
    _valueReferences: *const u32,
    _nValueReferences: usize,
    _valueSizes: *const usize,
    _values: *const *const u8,
    _nValues: usize,
) -> FmiStatus {
    unsafe { super::unsupported(instance, "fmi3SetBinary") }
}

/// Not supported. Logs the reason, and returns `Error`.
///
/// # Safety
///
/// The instance pointer must be NULL or come from the instantiate function of this FMU, and not be
/// freed.
#[no_mangle]
#[allow(non_snake_case)]
pub unsafe extern "C" fn fmi3SetClock(
    instance: *mut ffi::c_void,
    _valueReferences: *const u32,
    _nValueReferences: usize,
    _values: *const bool,
) -> FmiStatus {
    unsafe { super::unsupported(instance, "fmi3SetClock") }
}

/// Not supported. Logs the reason, and returns `Error`.
///
/// # Safety
///
/// The instance pointer must be NULL or come from the instantiate function of this FMU, and not be
/// freed.
#[no_mangle]
#[allow(non_snake_case)]
pub unsafe extern "C" fn fmi3SetIntervalDecimal(
    instance: *mut ffi::c_void,
    _valueReferences: *const u32,
    _nValueReferences: usize,
    _intervals: *const f64,
) -> FmiStatus {
    unsafe { super::unsupported(instance, "fmi3SetIntervalDecimal") }
}

/// Not supported. Logs the reason, and returns `Error`.
///
/// # Safety
///
/// The instance pointer must be NULL or come from the instantiate function of this FMU, and not be
/// freed.
#[no_mangle]
#[allow(non_snake_case)]
pub unsafe extern "C" fn fmi3SetIntervalFraction(
    instance: *mut ffi::c_void,
    _valueReferences: *const u32,
    _nValueReferences: usize,
    _intervalCounters: *const u64,
    _resolutions: *const u64
) -> FmiStatus {
    unsafe { super::unsupported(instance, "fmi3SetIntervalFraction") }
}

/// Not supported. Logs the reason, and returns `Error`.
///
/// # Safety
///
/// The instance pointer must be NULL or come from the instantiate function of this FMU, and not be
/// freed.
#[no_mangle]
#[allow(non_snake_case)]
pub unsafe extern "C" fn fmi3SetShiftDecimal(
    instance: *mut ffi::c_void,
    _valueReferences: *const u32,
    _nValueReferences: usize,
    _shifts: *const f64,
) -> FmiStatus {
    unsafe { super::unsupported(instance, "fmi3SetShiftDecimal") }
}

/// Not supported. Logs the reason, and returns `Error`.
///
/// # Safety
///
/// The instance pointer must be NULL or come from the instantiate function of this FMU, and not be
/// freed.
#[no_mangle]
#[allow(non_snake_case)]
pub unsafe extern "C" fn fmi3SetShiftFraction(
    instance: *mut ffi::c_void,
    _valueReferences: *const u32,
    _nValueReferences: usize,
    _shiftCounters: *const u64,
    _resolutions: *const u64
) -> FmiStatus {
    unsafe { super::unsupported(instance, "fmi3SetShiftFraction") }
}