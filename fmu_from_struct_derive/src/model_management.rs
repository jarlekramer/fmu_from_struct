//! Module for generating the code for "model management" functions. This means the following:
//! - initialization of the model before the parameters are read from the model description
//! - updating the model with the parameters from the model description
//! - freeing the model when the simulation is done

use proc_macro2::TokenStream as TokenStream2;

use quote::quote;

use crate::exported_unsafe_function_attributes;
use crate::fmi_version::FmiVersion;
use crate::field_information::FieldInformation;

/// Generates code that gets the FMU instance wrapper, `fmu_instance`, and the user struct,
/// `instance`, from the instance pointer. Returns `FmiStatus::Error` from the surrounding function
/// if the instance pointer is NULL, so it can only be used in functions that return `FmiStatus`.
pub fn get_instance(structure_name: &syn::Ident) -> TokenStream2 {
    quote! {
        if instance_ptr.is_null() {
            return FmiStatus::Error;
        }

        let fmu_instance: &mut FmuInstance<#structure_name> = 
            &mut *instance_ptr.cast::<FmuInstance<#structure_name>>();
        let instance: &mut #structure_name = &mut fmu_instance.model
    }
}

/// Same as `get_instance`, but only gives the FMU instance wrapper, `fmu_instance`. Used in
/// functions that do not need the user struct.
pub fn get_fmu_instance(structure_name: &syn::Ident) -> TokenStream2 {
    quote! {
        if instance_ptr.is_null() {
            return FmiStatus::Error;
        }

        let fmu_instance: &mut FmuInstance<#structure_name> = 
            &mut *instance_ptr.cast::<FmuInstance<#structure_name>>()
    }
}

/// Wraps the code in `std::panic::catch_unwind`, so that panics in user code are not propagated
/// through the C interface, which would abort the program. A panic is converted to the
/// `panic_value`.
pub fn catch_panic(code: TokenStream2, panic_value: TokenStream2) -> TokenStream2 {
    quote! {
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| { #code })) {
            Ok(value) => value,
            Err(_) => #panic_value,
        }
    }
}

pub fn impl_init_functions(
    fmi_version: FmiVersion, 
    model_name: &syn::Ident, 
    fmu_info_field_name: Option<syn::Ident>,
    fields: &[FieldInformation],
    model_description_id: &str,
) -> TokenStream2 {
    let instantiate_tokens = impl_instantiate(
        fmi_version, 
        model_name, 
        fmu_info_field_name.clone(),
        fields,
        model_description_id
    );
    let setup_experiment_tokens = impl_setup_experiment(fmi_version, model_name);
    let enter_tokens = impl_enter_initialization_mode(fmi_version, model_name);
    let exit_tokens = impl_exit_initialization_mode(fmi_version, model_name);
    let reset_tokes = impl_reset(fmi_version, model_name, fmu_info_field_name.clone());

    quote! {
        #instantiate_tokens
        #setup_experiment_tokens
        #enter_tokens
        #exit_tokens
        #reset_tokes
    }
}

/// First initialization the model, before the parameters are read from the model description.
///
/// Returns NULL, which means that the instantiation failed, if the arguments ask for something
/// that the FMU can not provide, or if the id does not match the one in the model description.
fn impl_instantiate(
    fmi_version: FmiVersion, 
    structure_name: &syn::Ident, 
    fmu_info_field_name: Option<syn::Ident>,
    fields: &[FieldInformation],
    model_description_id: &str,
) -> TokenStream2 {
    let attributes = exported_unsafe_function_attributes();

    let function_signature = match fmi_version {
        FmiVersion::Fmi2 => quote! {
            #attributes
            pub unsafe extern "C" fn fmi2Instantiate(
                instance_name: *const ffi::c_char,
                // fmi2Type, taken as an integer, as an invalid value from the importer would be
                // undefined behaviour for a Rust enum
                fmu_type: i32,
                fmu_guid: *const ffi::c_char,
                resource_path: *const ffi::c_char,
                _functions: *const fmi2CallbackFunctions,
                _visible: i32,
                _logging_on: i32,
            ) -> *mut ffi::c_void 
        },
        FmiVersion::Fmi3 => quote! {
            #attributes
            pub unsafe extern "C" fn fmi3InstantiateCoSimulation(
                instance_name: *const ffi::c_char,
                instantiation_token: *const ffi::c_char,
                resource_path: *const ffi::c_char,
                _visible: bool,
                _logging_on: bool,
                event_mode_used: bool,
                _early_return_allowed: bool,
                _required_intermediate_variables: *const u32,
                _n_required_intermediate_variables: usize,
                _instance_environment: *mut ffi::c_void,
                _log_message: Option<fmi3LogMessageCallback>,
                _intermediate_update: Option<fmi3IntermediateUpdateCallback>,
            ) -> *mut ffi::c_void 
        },
    };

    // Checks of the arguments, which give NULL if they fail:
    // - The guid / instantiation token must be the same as in the model description, as otherwise
    //   the model description and the library do not belong together. The standard does not allow
    //   NULL.
    // - FMI 2: only co-simulation is supported.
    // - FMI 3: event mode is not supported (hasEventMode is not set in the model description), and
    //   the standard says that the FMU must raise an error if the importer asks for it.
    let check_arguments_tokens = match fmi_version {
        FmiVersion::Fmi2 => quote! {
            if fmu_type != fmi2Type::fmi2CoSimulation as i32 {
                return ptr::null_mut();
            }

            if fmu_guid.is_null() ||
                ffi::CStr::from_ptr(fmu_guid).to_bytes() != #model_description_id.as_bytes()
            {
                return ptr::null_mut();
            }
        },
        FmiVersion::Fmi3 => quote! {
            if event_mode_used {
                return ptr::null_mut();
            }

            if instantiation_token.is_null() ||
                ffi::CStr::from_ptr(instantiation_token).to_bytes() != #model_description_id.as_bytes()
            {
                return ptr::null_mut();
            }
        },
    };

    let fmi_major_version: u32 = match fmi_version {
        FmiVersion::Fmi2 => 2,
        FmiVersion::Fmi3 => 3,
    };

    // The instance name and resource path are only used by the FMU info field
    let fmu_info_code = if let Some(field_name) = fmu_info_field_name {
        quote! {
            let instance_name: String = if instance_name.is_null() {
                String::new()
            } else {
                ffi::CStr::from_ptr(instance_name).to_string_lossy().into_owned()
            };

            instance.#field_name = FmuInfo {
                name: instance_name,
                resource_path: resource_path_from_c_str(resource_path, #fmi_major_version),
            };
        }
    } else {
        quote! {
            let _ = (instance_name, resource_path);
        }
    };
    
    // Find the fields with custom start values
    let mut fields_with_start_value: Vec<syn::Ident> = vec![];
    let mut start_value_tokens: Vec<TokenStream2> = vec![];
    for field in fields.iter() {
        if let Some(tokens) = field.start_value_tokens() {
            fields_with_start_value.push(field.name.clone());
            start_value_tokens.push(tokens);
        }
    }

    let instantiate_code = catch_panic(
        quote! {
            // The box is needed to avoid the model to be dropped when it goes out of scope.
            let mut fmu_instance = Box::new(
                FmuInstance::new(#structure_name::default())
            );

            let instance = &mut fmu_instance.model;
            
            // Add custom start values here
            #(
                instance.#fields_with_start_value = #start_value_tokens;
            )*
            
            // Add the FMU info field if present
            #fmu_info_code

            Box::into_raw(fmu_instance).cast::<ffi::c_void>()
        },
        quote! { ptr::null_mut() }
    );
    
    quote! {
        #function_signature {
            unsafe {
                #check_arguments_tokens

                #instantiate_code
            }
        }
    }
}

/// FMI 2 only: stores the experiment setup. In FMI 3, the experiment setup is given as arguments to
/// `fmi3EnterInitializationMode` instead.
fn impl_setup_experiment(fmi_version: FmiVersion, structure_name: &syn::Ident) -> TokenStream2 {
    if fmi_version != FmiVersion::Fmi2 {
        return quote! {};
    }

    let fmu_instance_tokens = get_fmu_instance(structure_name);
    let attributes = exported_unsafe_function_attributes();

    quote! {
        #attributes
        pub unsafe extern "C" fn fmi2SetupExperiment(
            instance_ptr: *mut ffi::c_void,
            tolerance_defined: i32,
            tolerance: f64,
            start_time: f64,
            stop_time_defined: i32,
            stop_time: f64,
        ) -> FmiStatus {
            unsafe {
                #fmu_instance_tokens;

                fmu_instance.set_experiment(ExperimentSetup::from_fmi_arguments(
                    tolerance_defined != 0,
                    tolerance,
                    start_time,
                    stop_time_defined != 0,
                    stop_time,
                ));
            }

            FmiStatus::Ok
        }
    }
}

/// Enters initialization mode. FMI 3 gets the experiment setup as arguments here, while FMI 2 gets
/// it from `fmi2SetupExperiment`, which must be called before this function.
fn impl_enter_initialization_mode(fmi_version: FmiVersion, structure_name: &syn::Ident) -> TokenStream2 {
    let fmu_instance_tokens = get_fmu_instance(structure_name);
    let attributes = exported_unsafe_function_attributes();

    match fmi_version {
        FmiVersion::Fmi2 => quote! {
            #attributes
            pub unsafe extern "C" fn fmi2EnterInitializationMode(instance_ptr: *mut ffi::c_void) -> FmiStatus {
                if instance_ptr.is_null() {
                    return FmiStatus::Error;
                }

                FmiStatus::Ok
            }
        },
        FmiVersion::Fmi3 => quote! {
            #attributes
            pub unsafe extern "C" fn fmi3EnterInitializationMode(
                instance_ptr: *mut ffi::c_void,
                tolerance_defined: bool,
                tolerance: f64,
                start_time: f64,
                stop_time_defined: bool,
                stop_time: f64,
            ) -> FmiStatus {
                unsafe {
                    #fmu_instance_tokens;

                    fmu_instance.set_experiment(ExperimentSetup::from_fmi_arguments(
                        tolerance_defined,
                        tolerance,
                        start_time,
                        stop_time_defined,
                        stop_time,
                    ));
                }

                FmiStatus::Ok
            }
        },
    }
}

fn impl_exit_initialization_mode(
    fmi_version: FmiVersion, 
    structure_name: &syn::Ident
) -> TokenStream2 {
    let function_signature = match fmi_version {
        FmiVersion::Fmi2 => {
            quote! { fmi2ExitInitializationMode(instance_ptr: *mut ffi::c_void) -> FmiStatus }
        },
        FmiVersion::Fmi3 => {
            quote! { fmi3ExitInitializationMode(instance_ptr: *mut ffi::c_void) -> FmiStatus }
        },
    };

    let instance_tokens = get_instance(structure_name);
    let attributes = exported_unsafe_function_attributes();

    let exit_code = catch_panic(
        quote! {
            // An error from the model means that it can not be initialized. The error message is
            // dropped, as logging is not supported yet.
            match instance.exit_initialization_mode(&experiment) {
                Ok(()) => FmiStatus::Ok,
                Err(_) => FmiStatus::Error,
            }
        },
        quote! { FmiStatus::Error }
    );

    quote! {
        #attributes
        pub unsafe extern "C" fn #function_signature {
            unsafe {
                #instance_tokens;

                // Copied, so that the closure in the panic handler only borrows the user struct
                let experiment: ExperimentSetup = fmu_instance.experiment;

                #exit_code
            }
        }
    }
}


/// Free the model when the simulation is done.
pub fn impl_free_instance(fmi_version: FmiVersion, structure_name: &syn::Ident) -> TokenStream2 {
    let function_name = match fmi_version {
        FmiVersion::Fmi2 => quote! { fmi2FreeInstance },
        FmiVersion::Fmi3 => quote! { fmi3FreeInstance },
    };

    let attributes = exported_unsafe_function_attributes();

    quote! {
        #attributes
        pub unsafe extern "C" fn #function_name(instance_ptr: *mut ffi::c_void) {
            if !instance_ptr.is_null() {
                // The box is dropped here, and the memory is deallocated
                drop(unsafe { Box::from_raw(instance_ptr.cast::<FmuInstance<#structure_name>>()) });
            }
        }
    }
}

/// Reset the model if necessary
pub fn impl_reset(
    fmi_version: FmiVersion, 
    structure_name: &syn::Ident, 
    fmu_info_field_name: Option<syn::Ident>
) -> TokenStream2 {
    let function_name = match fmi_version {
        FmiVersion::Fmi2 => quote! { fmi2Reset },
        FmiVersion::Fmi3 => quote! { fmi3Reset },
    };

    let instance_tokens = get_instance(structure_name);
    let attributes = exported_unsafe_function_attributes();

    let fmu_info_clone_tokens = if let Some(field_name) = &fmu_info_field_name {
        quote! { let fmu_info = instance.#field_name.clone(); }
    } else {
        quote! {}
    };

    let fmu_info_set_tokens = if let Some(field_name) = &fmu_info_field_name {
        quote! { instance.#field_name = fmu_info; }
    } else {
        quote! {}
    };

    let reset_code = catch_panic(
        quote! {
            #fmu_info_clone_tokens

            *instance = #structure_name::default();

            #fmu_info_set_tokens

            FmiStatus::Ok
        },
        quote! { FmiStatus::Error }
    );

    quote! {
        #attributes
        pub unsafe extern "C" fn #function_name(instance_ptr: *mut ffi::c_void) -> FmiStatus {
            unsafe {
                #instance_tokens;

                let status = #reset_code;

                // The experiment setup and time belong to a single simulation run, and must be
                // given again by the importer before the next run
                fmu_instance.reset_simulation_run();

                status
            }
        }
    }
}

