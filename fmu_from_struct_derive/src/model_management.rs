//! Module for generating the code for "model management" functions. This means the following:
//! - initialization of the model before the parameters are read from the model description
//! - updating the model with the parameters from the model description
//! - freeing the model when the simulation is done

use proc_macro2::TokenStream as TokenStream2;

use quote::{quote, quote_spanned};
use syn::spanned::Spanned;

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

/// Implements `Default` for the struct. Fields with a `start_value` attribute get that value, and
/// all other fields, including private ones, get the value from `Default` for their type. This
/// makes `Default` the single definition of the start state of the model, so that it is the same
/// after instantiation and after a reset, and the same as the start values in the model
/// description.
pub fn impl_default(input: &syn::DeriveInput, fields: &[FieldInformation]) -> TokenStream2 {
    let structure_name = &input.ident;
    let (impl_generics, type_generics, where_clause) = input.generics.split_for_impl();

    // FieldInformation::parse has already checked that this is a struct with named fields
    let all_fields = match &input.data {
        syn::Data::Struct(syn::DataStruct { fields: syn::Fields::Named(named), .. }) => &named.named,
        _ => unreachable!("Only structs with named fields are supported"),
    };

    let field_values = all_fields.iter().map(|field| {
        let name = field.ident.as_ref().expect("Only named fields are supported");

        let start_value = fields.iter()
            .find(|field_information| field_information.name == *name)
            .and_then(FieldInformation::start_value_tokens);

        match start_value {
            Some(tokens) => quote! { #name: #tokens },
            None => {
                // Spanned on the field type, so that a type without Default is reported at the
                // field, and not at the derive
                let field_type = &field.ty;
                quote_spanned! { field_type.span() =>
                    #name: <#field_type as ::core::default::Default>::default()
                }
            },
        }
    });

    quote! {
        impl #impl_generics ::core::default::Default for #structure_name #type_generics #where_clause {
            fn default() -> Self {
                Self {
                    #(#field_values,)*
                }
            }
        }
    }
}

pub fn impl_init_functions(
    fmi_version: FmiVersion,
    model_name: &syn::Ident,
    model_description_id: &str,
) -> TokenStream2 {
    let instantiate_tokens = impl_instantiate(
        fmi_version,
        model_name,
        model_description_id
    );
    let setup_experiment_tokens = impl_setup_experiment(fmi_version, model_name);
    let enter_tokens = impl_enter_initialization_mode(fmi_version, model_name);
    let exit_tokens = impl_exit_initialization_mode(fmi_version, model_name);
    let reset_tokes = impl_reset(fmi_version, model_name);

    quote! {
        #instantiate_tokens
        #setup_experiment_tokens
        #enter_tokens
        #exit_tokens
        #reset_tokes
    }
}

/// First initialization the model, before the parameters are read from the model description. The
/// model is created with `Default`, which the macro implements with the start values.
///
/// Returns NULL, which means that the instantiation failed, if the arguments ask for something
/// that the FMU can not provide, or if the id does not match the one in the model description.
fn impl_instantiate(
    fmi_version: FmiVersion,
    structure_name: &syn::Ident,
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
                functions: *const fmi2CallbackFunctions,
                _visible: i32,
                logging_on: i32,
            ) -> *mut ffi::c_void 
        },
        FmiVersion::Fmi3 => quote! {
            #attributes
            pub unsafe extern "C" fn fmi3InstantiateCoSimulation(
                instance_name: *const ffi::c_char,
                instantiation_token: *const ffi::c_char,
                resource_path: *const ffi::c_char,
                _visible: bool,
                logging_on: bool,
                event_mode_used: bool,
                _early_return_allowed: bool,
                _required_intermediate_variables: *const u32,
                _n_required_intermediate_variables: usize,
                instance_environment: *mut ffi::c_void,
                log_message: Option<fmi3LogMessageCallback>,
                _intermediate_update: Option<fmi3IntermediateUpdateCallback>,
            ) -> *mut ffi::c_void 
        },
    };

    // The logger is created first, so that the reason for a failed instantiation can be logged,
    // as the standard requires. It copies what it needs from the arguments.
    let create_logger_tokens = match fmi_version {
        FmiVersion::Fmi2 => quote! {
            let logger = Logger::from_fmi2_arguments(functions, instance_name, logging_on != 0);
        },
        FmiVersion::Fmi3 => quote! {
            let logger = Logger::from_fmi3_arguments(log_message, instance_environment, logging_on);
        },
    };

    let (function_name, id_name) = match fmi_version {
        FmiVersion::Fmi2 => ("fmi2Instantiate", "fmuGUID"),
        FmiVersion::Fmi3 => ("fmi3InstantiateCoSimulation", "instantiationToken"),
    };

    let id_argument = match fmi_version {
        FmiVersion::Fmi2 => quote! { fmu_guid },
        FmiVersion::Fmi3 => quote! { instantiation_token },
    };

    // Checks of the arguments, which give NULL if they fail:
    // - FMI 2: only co-simulation is supported.
    // - FMI 3: event mode is not supported (hasEventMode is not set in the model description), and
    //   the standard says that the FMU must raise an error if the importer asks for it.
    // - The guid / instantiation token must be the same as in the model description, as otherwise
    //   the model description and the library do not belong together. The standard does not allow
    //   NULL.
    let check_interface_tokens = match fmi_version {
        FmiVersion::Fmi2 => quote! {
            if fmu_type != fmi2Type::fmi2CoSimulation as i32 {
                logger.log(LogCategory::StatusError, format_args!(
                    "fmi2Instantiate: fmuType is {}, but only fmi2CoSimulation ({}) is supported",
                    fmu_type,
                    fmi2Type::fmi2CoSimulation as i32,
                ));

                return ptr::null_mut();
            }
        },
        FmiVersion::Fmi3 => quote! {
            if event_mode_used {
                logger.log(LogCategory::StatusError, format_args!(
                    "fmi3InstantiateCoSimulation: eventModeUsed is true, but the FMU does not support event mode"
                ));

                return ptr::null_mut();
            }
        },
    };

    let check_id_tokens = quote! {
        if #id_argument.is_null() {
            logger.log(LogCategory::StatusError, format_args!(
                "{}: the {} is NULL", #function_name, #id_name
            ));

            return ptr::null_mut();
        }

        let given_id = ffi::CStr::from_ptr(#id_argument);

        if given_id.to_bytes() != #model_description_id.as_bytes() {
            logger.log(LogCategory::StatusError, format_args!(
                "{}: the {} is '{}', but the FMU has '{}'. The model description and the binary \
                do not belong to the same build of the model.",
                #function_name,
                #id_name,
                given_id.to_string_lossy(),
                #model_description_id,
            ));

            return ptr::null_mut();
        }
    };

    let fmi_major_version: u32 = match fmi_version {
        FmiVersion::Fmi2 => 2,
        FmiVersion::Fmi3 => 3,
    };

    quote! {
        #function_signature {
            unsafe {
                #create_logger_tokens

                #check_interface_tokens

                #check_id_tokens

                // The model is created with Default, which may panic in user code, e.g., for a
                // private field with a custom Default. The instance name and resource path are
                // stored in the wrapper, and passed to the model in exit_initialization_mode.
                let created = std::panic::catch_unwind(|| {
                    let model = #structure_name::default();

                    let instance_info = InstanceInfo::from_fmi_arguments(
                        instance_name,
                        resource_path,
                        #fmi_major_version,
                    );

                    (model, instance_info)
                });

                match created {
                    Ok((model, instance_info)) => {
                        // The box is needed to avoid the model to be dropped when it goes out of
                        // scope.
                        let fmu_instance = Box::new(FmuInstance::new(model, instance_info, logger));

                        Box::into_raw(fmu_instance).cast::<ffi::c_void>()
                    },
                    Err(panic_payload) => {
                        logger.log(LogCategory::StatusError, format_args!(
                            "{}: creating the model with Default panicked: {}",
                            #function_name,
                            panic_message(&*panic_payload),
                        ));

                        ptr::null_mut()
                    },
                }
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
    let function_name = match fmi_version {
        FmiVersion::Fmi2 => quote! { fmi2ExitInitializationMode },
        FmiVersion::Fmi3 => quote! { fmi3ExitInitializationMode },
    };

    let function_name_string = function_name.to_string();

    let instance_tokens = get_instance(structure_name);
    let attributes = exported_unsafe_function_attributes();

    quote! {
        #attributes
        pub unsafe extern "C" fn #function_name(instance_ptr: *mut ffi::c_void) -> FmiStatus {
            unsafe {
                #instance_tokens;

                // Borrowed before the closure in the panic handler, so that the closure only
                // captures the two disjoint fields, and not the whole wrapper, also in crates with
                // an edition before 2021
                let context: &InitializationContext = &fmu_instance.context;

                let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    instance.exit_initialization_mode(context)
                }));

                // An error from the model means that it can not be initialized. An error and a
                // panic are treated the same way, and the message is logged.
                match result {
                    Ok(Ok(())) => FmiStatus::Ok,
                    Ok(Err(error)) => fmu_instance.logger.error(format_args!(
                        "{}: exit_initialization_mode failed: {}",
                        #function_name_string,
                        error_message(&*error),
                    )),
                    Err(panic_payload) => fmu_instance.logger.error(format_args!(
                        "{}: exit_initialization_mode panicked: {}",
                        #function_name_string,
                        panic_message(&*panic_payload),
                    )),
                }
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

/// Resets the model to the state it had after instantiation. The model is created again with
/// `Default`, which the macro implements with the start values.
pub fn impl_reset(
    fmi_version: FmiVersion, 
    structure_name: &syn::Ident, 
) -> TokenStream2 {
    let function_name = match fmi_version {
        FmiVersion::Fmi2 => quote! { fmi2Reset },
        FmiVersion::Fmi3 => quote! { fmi3Reset },
    };

    let function_name_string = function_name.to_string();

    let instance_tokens = get_instance(structure_name);
    let attributes = exported_unsafe_function_attributes();

    quote! {
        #attributes
        pub unsafe extern "C" fn #function_name(instance_ptr: *mut ffi::c_void) -> FmiStatus {
            unsafe {
                #instance_tokens;

                // The model is created again with Default, which may panic in user code. The old
                // model is kept in that case.
                let status = match std::panic::catch_unwind(#structure_name::default) {
                    Ok(model) => {
                        *instance = model;

                        FmiStatus::Ok
                    },
                    Err(panic_payload) => fmu_instance.logger.error(format_args!(
                        "{}: creating the model with Default panicked: {}",
                        #function_name_string,
                        panic_message(&*panic_payload),
                    )),
                };

                // The experiment setup and time belong to a single simulation run, and must be
                // given again by the importer before the next run. The instance information is
                // kept, and passed to the model again in the next exit_initialization_mode
                fmu_instance.reset_simulation_run();

                status
            }
        }
    }
}

