//! Implements the `do_step` function for the generated FMU struct.

use proc_macro2::TokenStream as TokenStream2;

use quote::quote;
use syn;

use crate::fmi_version::FmiVersion;
use crate::model_management::{get_fmu_instance, catch_panic};

pub fn impl_do_step(fmi_version: FmiVersion, structure_name: &syn::Ident) -> TokenStream2 {
    let function_signature = match fmi_version {
        FmiVersion::Fmi2 => quote! {
            #[no_mangle]
            #[allow(non_snake_case)]
            pub extern "C" fn fmi2DoStep(
                instance_ptr: *mut ffi::c_void,
                current_communication_point: f64,
                communication_step_size: f64,
                _no_set_fmu_state_prior_to_current_point: i32,
            ) -> FmiStatus
        },
        FmiVersion::Fmi3 => quote! {
            #[no_mangle]
            #[allow(non_snake_case)]
            pub extern "C" fn fmi3DoStep(
                instance_ptr: *mut ffi::c_void,
                current_communication_point: f64,
                communication_step_size: f64,
                _no_set_fmu_state_prior_to_current_point: bool,
                event_handling_needed: *mut bool,
                terminate_simulation: *mut bool,
                early_return: *mut bool,
                last_successful_time: *mut f64,
            ) -> FmiStatus
        },
    };

    let fmu_instance_tokens = get_fmu_instance(structure_name);

    // The output arguments in FMI 3 are required, so NULL pointers are an error
    let check_outputs_tokens = match fmi_version {
        FmiVersion::Fmi2 => quote! {},
        FmiVersion::Fmi3 => quote! {
            if event_handling_needed.is_null() ||
                terminate_simulation.is_null() ||
                early_return.is_null() ||
                last_successful_time.is_null()
            {
                return FmiStatus::Error;
            }
        },
    };

    // The status returned when the model asks to terminate the simulation. In FMI 3, the request
    // is given by the `terminateSimulation` output, and the step is successful. In FMI 2, the
    // standard uses `fmi2Discard`, after which the importer can check `fmi2Terminated` and
    // `fmi2LastSuccessfulTime` with the status functions.
    let terminate_status_tokens = match fmi_version {
        FmiVersion::Fmi2 => quote! { FmiStatus::Discard },
        FmiVersion::Fmi3 => quote! { FmiStatus::Ok },
    };

    // The output arguments in FMI 3 are always written, also when the step fails. The standard
    // says that the values are undefined after an error, but writing them avoids that importers
    // read uninitialized memory. Events and early return are not supported, so these are always
    // false.
    let write_outputs_tokens = match fmi_version {
        FmiVersion::Fmi2 => quote! {},
        FmiVersion::Fmi3 => quote! {
            *event_handling_needed = false;
            *terminate_simulation = fmu_instance.terminated;
            *early_return = false;
            *last_successful_time = fmu_instance.current_time;
        },
    };

    // An error from the model and a panic are treated the same way, as a failed step. The error
    // message is dropped, as logging is not supported yet.
    let do_step_code = catch_panic(
        quote! {
            instance.do_step(current_communication_point, communication_step_size).ok()
        },
        quote! { None }
    );

    let tokens = quote! {
        #function_signature {
            unsafe {
                #fmu_instance_tokens;

                #check_outputs_tokens

                // The step must start at the current time of the FMU, have a positive step size,
                // not go past the stop time, and not come after a request to terminate. The model
                // is not called otherwise.
                let outcome: Option<StepOutcome> = if fmu_instance.is_valid_step(
                    current_communication_point,
                    communication_step_size
                ) {
                    let instance: &mut #structure_name = &mut fmu_instance.model;

                    #do_step_code
                } else {
                    None
                };

                // After a successful step, the FMU has reached the end of the step. Otherwise,
                // the time is unchanged.
                let status = match outcome {
                    Some(outcome) => {
                        fmu_instance.current_time = current_communication_point + communication_step_size;

                        match outcome {
                            StepOutcome::Continue => FmiStatus::Ok,
                            StepOutcome::Terminate => {
                                fmu_instance.terminated = true;

                                #terminate_status_tokens
                            },
                        }
                    },
                    None => FmiStatus::Error,
                };

                #write_outputs_tokens

                status
            }
        }
    };

    tokens
}

/// FMI 2 only: implements `fmi2GetRealStatus` and `fmi2GetBooleanStatus`, which the importer can
/// use to find the time of the last successful step and whether the model has asked to terminate
/// the simulation. Other status kinds can not be retrieved, and give `Discard`, as required by the
/// standard. The remaining status functions are in the unimplemented functions, as they do not
/// need the instance.
///
/// The status kind is taken as an integer, as an invalid value from the importer would be
/// undefined behaviour for a Rust enum.
pub fn impl_status_functions(fmi_version: FmiVersion, structure_name: &syn::Ident) -> TokenStream2 {
    if fmi_version != FmiVersion::Fmi2 {
        return quote! {};
    }

    let fmu_instance_tokens = get_fmu_instance(structure_name);

    quote! {
        #[no_mangle]
        #[allow(non_snake_case)]
        pub extern "C" fn fmi2GetRealStatus(
            instance_ptr: *mut ffi::c_void,
            status_kind: i32,
            value: *mut f64,
        ) -> FmiStatus {
            unsafe {
                #fmu_instance_tokens;

                if value.is_null() {
                    return FmiStatus::Error;
                }

                if status_kind == fmi2StatusKind::fmi2LastSuccessfulTime as i32 {
                    *value = fmu_instance.current_time;

                    FmiStatus::Ok
                } else {
                    FmiStatus::Discard
                }
            }
        }

        #[no_mangle]
        #[allow(non_snake_case)]
        pub extern "C" fn fmi2GetBooleanStatus(
            instance_ptr: *mut ffi::c_void,
            status_kind: i32,
            value: *mut i32,
        ) -> FmiStatus {
            unsafe {
                #fmu_instance_tokens;

                if value.is_null() {
                    return FmiStatus::Error;
                }

                if status_kind == fmi2StatusKind::fmi2Terminated as i32 {
                    *value = if fmu_instance.terminated { 1 } else { 0 };

                    FmiStatus::Ok
                } else {
                    FmiStatus::Discard
                }
            }
        }
    }
}
