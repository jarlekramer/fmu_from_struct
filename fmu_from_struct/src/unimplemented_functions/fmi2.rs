use crate::fmi_types::fmi2::*;
use crate::fmi_types::common::*;

use std::ffi;

// ------------------------------- Model management ------------------------------------------------
#[no_mangle]
#[allow(non_snake_case)]
pub extern "C" fn fmi2Terminate(
    _instance: *mut ffi::c_void,
) -> FmiStatus {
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
pub unsafe extern "C" fn fmi2CancelStep(
    instance: *mut ffi::c_void,
) -> FmiStatus {
    unsafe { super::unsupported(instance, "fmi2CancelStep") }
}

// ------------------------------- Getting and setting variables -----------------------------------
/// Not supported. Logs the reason, and returns `Error`.
///
/// # Safety
///
/// The instance pointer must be NULL or come from the instantiate function of this FMU, and not be
/// freed.
#[no_mangle]
#[allow(non_snake_case)]
pub unsafe extern "C" fn fmi2GetDirectionalDerivative(
    instance: *mut ffi::c_void,
    _unknown_value_references: *const u32,
    _n_unknowns: usize,
    _known_value_references: *const u32,
    _n_knowns: usize,
    _delta_knowns: *const f64,
    _delta_unknowns: *mut f64,
) -> FmiStatus {
    unsafe { super::unsupported(instance, "fmi2GetDirectionalDerivative") }
}

/// Not supported. Logs the reason, and returns `Error`.
///
/// # Safety
///
/// The instance pointer must be NULL or come from the instantiate function of this FMU, and not be
/// freed.
#[no_mangle]
#[allow(non_snake_case)]
pub unsafe extern "C" fn fmi2SetRealInputDerivatives(
    instance: *mut ffi::c_void,
    _vr: *const u32,
    _nvr: usize,
    _order: *const i32,
    _value: *const f64,
) -> FmiStatus {
    unsafe { super::unsupported(instance, "fmi2SetRealInputDerivatives") }
}

/// Not supported. Logs the reason, and returns `Error`.
///
/// # Safety
///
/// The instance pointer must be NULL or come from the instantiate function of this FMU, and not be
/// freed.
#[no_mangle]
#[allow(non_snake_case)]
pub unsafe extern "C" fn fmi2GetRealOutputDerivatives(
    instance: *mut ffi::c_void,
    _vr: *const u32,
    _nvr: usize,
    _order: *const i32,
    _value: *mut f64,
) -> FmiStatus {
    unsafe { super::unsupported(instance, "fmi2GetRealOutputDerivatives") }
}

/// The FMU does not provide this status information. Logs the reason, and returns `Discard`, as
/// the standard requires.
///
/// # Safety
///
/// The instance pointer must be NULL or come from the instantiate function of this FMU, and not be
/// freed.
#[no_mangle]
#[allow(non_snake_case)]
pub unsafe extern "C" fn fmi2GetStatus(
    instance: *mut ffi::c_void,
    _status_kind: i32, // fmi2StatusKind, as an integer to avoid undefined behaviour for invalid values
    _value: *mut FmiStatus,
) -> FmiStatus {
    unsafe { super::status_not_provided(instance, "fmi2GetStatus") }
}

/// The FMU does not provide this status information. Logs the reason, and returns `Discard`, as
/// the standard requires.
///
/// # Safety
///
/// The instance pointer must be NULL or come from the instantiate function of this FMU, and not be
/// freed.
#[no_mangle]
#[allow(non_snake_case)]
pub unsafe extern "C" fn fmi2GetIntegerStatus(
    instance: *mut ffi::c_void,
    _status_kind: i32, // fmi2StatusKind, as an integer to avoid undefined behaviour for invalid values
    _value: *mut i32,
) -> FmiStatus {
    unsafe { super::status_not_provided(instance, "fmi2GetIntegerStatus") }
}

/// The FMU does not provide this status information. Logs the reason, and returns `Discard`, as
/// the standard requires.
///
/// # Safety
///
/// The instance pointer must be NULL or come from the instantiate function of this FMU, and not be
/// freed.
#[no_mangle]
#[allow(non_snake_case)]
pub unsafe extern "C" fn fmi2GetStringStatus(
    instance: *mut ffi::c_void,
    _status_kind: i32, // fmi2StatusKind, as an integer to avoid undefined behaviour for invalid values
    _value: *mut *const ffi::c_char,
) -> FmiStatus {
    unsafe { super::status_not_provided(instance, "fmi2GetStringStatus") }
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
pub unsafe extern "C" fn fmi2EnterEventMode(instance: *mut ffi::c_void) -> FmiStatus {
    unsafe { super::unsupported(instance, "fmi2EnterEventMode") }
}

/// Not supported. Logs the reason, and returns `Error`.
///
/// # Safety
///
/// The instance pointer must be NULL or come from the instantiate function of this FMU, and not be
/// freed.
#[no_mangle]
#[allow(non_snake_case)]
pub unsafe extern "C" fn fmi2NewDiscreteStates(
    instance: *mut ffi::c_void,
    _event_info: *mut fmi2EventInfo,
) -> FmiStatus {
    unsafe { super::unsupported(instance, "fmi2NewDiscreteStates") }
}

/// Not supported. Logs the reason, and returns `Error`.
///
/// # Safety
///
/// The instance pointer must be NULL or come from the instantiate function of this FMU, and not be
/// freed.
#[no_mangle]
#[allow(non_snake_case)]
pub unsafe extern "C" fn fmi2EnterContinuousTimeMode(instance: *mut ffi::c_void) -> FmiStatus {
    unsafe { super::unsupported(instance, "fmi2EnterContinuousTimeMode") }
}

/// Not supported. Logs the reason, and returns `Error`.
///
/// # Safety
///
/// The instance pointer must be NULL or come from the instantiate function of this FMU, and not be
/// freed.
#[no_mangle]
#[allow(non_snake_case)]
pub unsafe extern "C" fn fmi2CompletedIntegratorStep(
    instance: *mut ffi::c_void,
    _no_set_fmu_state_prior_to_current_point: i32,
    _enter_event_mode: *mut i32,
    _terminate_simulation: *mut i32,
) -> FmiStatus {
    unsafe { super::unsupported(instance, "fmi2CompletedIntegratorStep") }
}

/// Not supported. Logs the reason, and returns `Error`.
///
/// # Safety
///
/// The instance pointer must be NULL or come from the instantiate function of this FMU, and not be
/// freed.
#[no_mangle]
#[allow(non_snake_case)]
pub unsafe extern "C" fn fmi2SetTime(
    instance: *mut ffi::c_void,
    _time: f64,
) -> FmiStatus {
    unsafe { super::unsupported(instance, "fmi2SetTime") }
}

/// Not supported. Logs the reason, and returns `Error`.
///
/// # Safety
///
/// The instance pointer must be NULL or come from the instantiate function of this FMU, and not be
/// freed.
#[no_mangle]
#[allow(non_snake_case)]
pub unsafe extern "C" fn fmi2SetContinuousStates(
    instance: *mut ffi::c_void,
    _states: *const f64,
    _n_states: usize,
) -> FmiStatus {
    unsafe { super::unsupported(instance, "fmi2SetContinuousStates") }
}

/// Not supported. Logs the reason, and returns `Error`.
///
/// # Safety
///
/// The instance pointer must be NULL or come from the instantiate function of this FMU, and not be
/// freed.
#[no_mangle]
#[allow(non_snake_case)]
pub unsafe extern "C" fn fmi2GetDerivatives(
    instance: *mut ffi::c_void,
    _derivatives: *mut f64,
    _n_states: usize,
) -> FmiStatus {
    unsafe { super::unsupported(instance, "fmi2GetDerivatives") }
}

/// Not supported. Logs the reason, and returns `Error`.
///
/// # Safety
///
/// The instance pointer must be NULL or come from the instantiate function of this FMU, and not be
/// freed.
#[no_mangle]
#[allow(non_snake_case)]
pub unsafe extern "C" fn fmi2GetEventIndicators(
    instance: *mut ffi::c_void,
    _event_indicators: *mut f64,
    _n_event_indicators: usize,
) -> FmiStatus {
    unsafe { super::unsupported(instance, "fmi2GetEventIndicators") }
}

/// Not supported. Logs the reason, and returns `Error`.
///
/// # Safety
///
/// The instance pointer must be NULL or come from the instantiate function of this FMU, and not be
/// freed.
#[no_mangle]
#[allow(non_snake_case)]
pub unsafe extern "C" fn fmi2GetContinuousStates(
    instance: *mut ffi::c_void,
    _states: *mut f64,
    _n_states: usize,
) -> FmiStatus {
    unsafe { super::unsupported(instance, "fmi2GetContinuousStates") }
}

/// Not supported. Logs the reason, and returns `Error`.
///
/// # Safety
///
/// The instance pointer must be NULL or come from the instantiate function of this FMU, and not be
/// freed.
#[no_mangle]
#[allow(non_snake_case)]
pub unsafe extern "C" fn fmi2GetNominalsOfContinuousStates(
    instance: *mut ffi::c_void,
    _nominals: *mut f64,
    _n_states: usize,
) -> FmiStatus {
    unsafe { super::unsupported(instance, "fmi2GetNominalsOfContinuousStates") }
}
