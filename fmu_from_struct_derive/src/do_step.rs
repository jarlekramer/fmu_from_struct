//! Implements the `do_step` function for the generated FMU struct.

use proc_macro2::TokenStream as TokenStream2;

use quote::quote;
use syn;

use crate::fmi_version::FmiVersion;
use crate::model_management::{get_instance, catch_panic};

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

    let instance_tokens = get_instance(structure_name);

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

    // The output arguments in FMI 3 are always written, also when the step fails. The standard
    // says that the values are undefined after an error, but writing them avoids that importers
    // read uninitialized memory. Events and early return are not supported, so these are always
    // false. Termination requests are not supported yet.
    let write_outputs_tokens = match fmi_version {
        FmiVersion::Fmi2 => quote! {},
        FmiVersion::Fmi3 => quote! {
            *event_handling_needed = false;
            *terminate_simulation = false;
            *early_return = false;
            *last_successful_time = fmu_instance.current_time;
        },
    };

    let do_step_code = catch_panic(
        quote! {
            instance.do_step(current_communication_point, communication_step_size);

            FmiStatus::Ok
        },
        quote! { FmiStatus::Error }
    );

    let tokens = quote! {
        #function_signature {
            unsafe {
                #instance_tokens;

                #check_outputs_tokens

                let status = #do_step_code;

                // After a successful step, the FMU has reached the end of the step. Otherwise,
                // the time is still at the start of the step.
                fmu_instance.current_time = if matches!(status, FmiStatus::Ok) {
                    current_communication_point + communication_step_size
                } else {
                    current_communication_point
                };

                #write_outputs_tokens

                status
            }
        }
    };

    tokens
}
