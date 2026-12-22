//! Implements the getters and setters for the variables in the FMI standard

use proc_macro2::TokenStream as TokenStream2;

use quote::quote;

use crate::exported_unsafe_function_attributes;
use super::field_information::FieldInformation;
use super::fmi_version::FmiVersion;
use super::model_management::get_instance;


/// Generates the getter functions for all variable types
pub fn impl_get_functions(fmi_version: FmiVersion, name: &syn::Ident, fields: &[FieldInformation]) -> TokenStream2 {
    let rust_types = get_rust_types(fmi_version);

    let mut functions: Vec<TokenStream2> = Vec::new();

    for t in rust_types {
        functions.push(impl_get_function(fmi_version, name, fields, &t));
    }

    quote! {
        #(#functions)*
    }
}

/// Generates the getter functions for all variable types
pub fn impl_set_functions(fmi_version: FmiVersion, name: &syn::Ident, fields: &[FieldInformation]) -> TokenStream2 {
    let rust_types = get_rust_types(fmi_version);

    let mut functions: Vec<TokenStream2> = Vec::new();

    for t in rust_types {
        functions.push(impl_set_function(fmi_version, name, fields, &t));
    }

    quote! {
        #(#functions)*
    }
}

/// Defines the rust types that should get getters and setters, based on the FMI version
fn get_rust_types(fmi_version: FmiVersion) -> Vec<syn::Ident> {
    let mut type_names = vec!["f64", "bool", "i32", "String"];

    if let FmiVersion::Fmi3 = fmi_version {
        type_names.extend(["f32", "i8", "i16", "i64", "u8", "u16", "u32", "u64"]);
    }

    type_names
        .into_iter()
        .map(|type_name| syn::Ident::new(type_name, proc_macro2::Span::call_site()))
        .collect()
}


/// Enum to distinguish between getter and setter functions in the function signature
enum Access {
    Get,
    Set,
}

/// The name of the getter or setter function, e.g., `fmi2GetReal` or `fmi3SetFloat64`
fn function_name(fmi_version: FmiVersion, field_type: &syn::Ident, access: &Access) -> syn::Ident {
    let access_type = match access {
        Access::Get => "Get",
        Access::Set => "Set",
    };

    quote::format_ident!(
        "{}{}{}",
        fmi_version.to_function_string(),
        access_type,
        FieldInformation::get_fmi_type_name(fmi_version, field_type)
    )
}

/// Generates function signature for getter and setter functions based on fmi version and field type
/// 
/// # Arguments
/// * `fmi_version` - The FMI version. Can be FMI2 or FMI3
/// * `field_type` - The type of the field to implement the get/set function for
/// * `access` - The type of the function. Can be Get or Set
fn function_signature(
    fmi_version: FmiVersion, 
    field_type: &syn::Ident, 
    access: Access
) -> TokenStream2 {
    let function_name = function_name(fmi_version, field_type, &access);

    let c_field_tokens = match field_type.to_string().as_str() {
        "String" => {
            match access {
                Access::Get => quote! { *mut *const ffi::c_char },
                Access::Set => quote! { *const *const ffi::c_char },
            }
        },
        // fmi2Boolean is an int, while fmi3Boolean is a C bool
        "bool" if fmi_version == FmiVersion::Fmi2 => {
            match access {
                Access::Get => quote! { *mut i32 },
                Access::Set => quote! { *const i32 },
            }
        },
        _ => {
            match access {
                Access::Get => quote! { *mut #field_type },
                Access::Set => quote! { *const #field_type },
            }
        }
    };

    let attributes = exported_unsafe_function_attributes();

    match fmi_version {
        FmiVersion::Fmi2 => quote! {
            #attributes
            pub unsafe extern "C" fn #function_name(
                instance_ptr: *mut ffi::c_void,
                value_references: *const u32,
                n_value_references: usize,
                values: #c_field_tokens,
            ) -> FmiStatus
        },
        FmiVersion::Fmi3 => quote! {
            #attributes
            pub unsafe extern "C" fn #function_name(
                instance_ptr: *mut ffi::c_void,
                value_references: *const u32,
                n_value_references: usize,
                values: #c_field_tokens,
                n_values: usize,
            ) -> FmiStatus
        },
    }
}


/// Generates the body of a getter or setter for a type without any variables. Returns
/// `FmiStatus::Ok` if `n_value_references` is 0 (a no-op, as the standard requires), and
/// `FmiStatus::Error` otherwise, logging the reason. The type of the user struct is not needed,
/// as the logger is at the start of the FMU instance.
fn no_variables_body(fmi_version: FmiVersion, field_type: &syn::Ident, access: &Access) -> TokenStream2 {
    let n_values_tokens = match fmi_version {
        FmiVersion::Fmi2 => quote! {},
        FmiVersion::Fmi3 => quote! { , n_values },
    };

    let function_name = function_name(fmi_version, field_type, access).to_string();
    let fmi_type_name = FieldInformation::get_fmi_type_name(fmi_version, field_type);

    quote! {
        if n_value_references == 0 {
            return FmiStatus::Ok;
        }

        let _ = (value_references, values #n_values_tokens);

        match unsafe { logger_from_instance_ptr(instance_ptr) } {
            Some(logger) => logger.error(format_args!(
                "{}: the FMU has no {} variables", #function_name, #fmi_type_name
            )),
            None => FmiStatus::Error,
        }
    }
}

/// Generates code that checks the array arguments of the getter and setter functions, and returns
/// `FmiStatus::Error` if they are invalid:
/// - The arrays can not be NULL, unless they are empty.
/// - FMI 3: `nValues` must be equal to `nValueReferences`, as all variables are scalars. The
///   standard adds `nValues` to make this check possible, and a too small value would otherwise
///   lead to writing or reading past the end of the importer's array.
fn check_array_arguments(fmi_version: FmiVersion, function_name: &str) -> TokenStream2 {
    let n_values_check = match fmi_version {
        FmiVersion::Fmi2 => quote! {},
        FmiVersion::Fmi3 => quote! {
            if n_values != n_value_references {
                return fmu_instance.logger.error(format_args!(
                    "{}: nValues is {}, but nValueReferences is {}. They must be equal, as all \
                    variables are scalars.",
                    #function_name, n_values, n_value_references
                ));
            }
        },
    };

    quote! {
        #n_values_check

        if n_value_references > 0 && (value_references.is_null() || values.is_null()) {
            return fmu_instance.logger.error(format_args!(
                "{}: the array of value references or the array of values is NULL, but \
                nValueReferences is {}",
                #function_name, n_value_references
            ));
        }
    }
}

/// Generates the arm of the match on the value reference that is used for unknown value references
fn unknown_value_reference_arm(fmi_version: FmiVersion, field_type: &syn::Ident, function_name: &str) -> TokenStream2 {
    let fmi_type_name = FieldInformation::get_fmi_type_name(fmi_version, field_type);

    quote! {
        _ => return fmu_instance.logger.error(format_args!(
            "{}: {} is not the value reference of a {} variable",
            #function_name, input_value_reference, #fmi_type_name
        )),
    }
}

/// Implements the getter function for a specific field type
/// 
/// # Arguments
/// * `fmi_version` - The FMI version. Can be FMI2 or FMI3
/// * `name` - The name of the struct that contains the model
/// * `all_fields` - A list of all fields in the struct
/// * `field_type` - The type of the field to implement the getter for
fn impl_get_function(
    fmi_version: FmiVersion, 
    name: &syn::Ident, 
    all_fields: &[FieldInformation], 
    field_type: &syn::Ident
) -> TokenStream2 {
    let function_signature = function_signature(fmi_version, field_type, Access::Get);
    let function_name = function_name(fmi_version, field_type, &Access::Get).to_string();

    let filtered_fields = FieldInformation::filter_on_type(all_fields, field_type);

    let instance_tokens = get_instance(name);

    let check_array_tokens = check_array_arguments(fmi_version, &function_name);
    let unknown_arm_tokens = unknown_value_reference_arm(fmi_version, field_type, &function_name);

    // FMI 3 has the independent variable, time, as a Float64 with value reference 0. Its value is
    // the current time of the FMU. It can only be read, so the setter is not changed.
    let has_time_variable = fmi_version == FmiVersion::Fmi3 && field_type == "f64";

    if filtered_fields.is_empty() && !has_time_variable {
        let body = no_variables_body(fmi_version, field_type, &Access::Get);

        quote! {
            #function_signature {
                #body
            }
        }
    } else {
        let field_value_references = filtered_fields.iter().map(|field| field.value_reference);

        let is_string = field_type == "String";

        // Strings are only borrowed, as they are copied into a C string anyway. The other types
        // are `Copy`.
        let field_values = filtered_fields.iter().map(|field| {
            let name = &field.name;

            if is_string {
                quote! { instance.#name.as_str() }
            } else {
                quote! { instance.#name }
            }
        });

        // The code that writes the value to the array. Takes the variable name, which is used in
        // error messages.
        let get_value_at_index = |variable_name: &str| match field_type.to_string().as_str() {
            "String" => {
                quote! {
                    // Strings with interior null bytes can not be represented as C strings
                    let Ok(c_string) = ffi::CString::new(value) else {
                        return fmu_instance.logger.error(format_args!(
                            "{}: the value of {} contains a NUL character, which can not be \
                            passed as a C string",
                            #function_name, #variable_name
                        ));
                    };

                    *values.add(i) = c_string.as_ptr();

                    // The string buffer owns the memory, so the pointer stays valid until the
                    // buffer is cleared
                    fmu_instance.string_buffer.push(c_string);
                }
            },
            "bool" if fmi_version == FmiVersion::Fmi2 => {
                quote! {
                    *values.add(i) = i32::from(value);
                }
            },
            _ => {
                quote! {
                    *values.add(i) = value;
                }
            }
        };

        let get_value_tokens = filtered_fields.iter()
            .map(|field| get_value_at_index(&field.name.to_string()));

        let time_variable_tokens = if has_time_variable {
            let get_time_tokens = get_value_at_index("time");

            quote! {
                0 => {
                    let value = fmu_instance.current_time;

                    #get_time_tokens
                }
            }
        } else {
            quote! {}
        };

        // The user struct is not used if the only variable is the time
        let unused_instance_tokens = if filtered_fields.is_empty() {
            quote! { let _ = &instance; }
        } else {
            quote! {}
        };

        // Strings returned from a previous call are freed when the getter is called again
        let clear_string_buffer = if is_string {
            quote! { fmu_instance.string_buffer.clear(); }
        } else {
            quote! {}
        };

        quote! {
            #function_signature {
                unsafe {
                    #instance_tokens;

                    #check_array_tokens

                    #clear_string_buffer

                    #unused_instance_tokens

                    for i in 0..n_value_references {
                        let input_value_reference = *value_references.add(i) as usize;

                        match input_value_reference {
                            #time_variable_tokens
                            #(
                                #field_value_references => {
                                    let value = #field_values;

                                    #get_value_tokens
                                }
                            )*
                            #unknown_arm_tokens
                        }
                    }
                }
                
                FmiStatus::Ok
            }
        }
    }
}

/// Implements the setter function for a specific field type
/// 
/// # Arguments
/// * `fmi_version` - The FMI version. Can be FMI2 or FMI3
/// * `name` - The name of the struct that contains the model
/// * `all_fields` - A list of all fields in the struct
/// * `field_type` - The type of the field to implement the getter for
fn impl_set_function(
    fmi_version: FmiVersion, 
    name: &syn::Ident, 
    all_fields: &[FieldInformation], 
    field_type: &syn::Ident
) -> TokenStream2 {   
    let function_signature = function_signature(fmi_version, field_type, Access::Set);
    let function_name = function_name(fmi_version, field_type, &Access::Set).to_string();

    let filtered_fields = FieldInformation::filter_on_type(all_fields, field_type);

    let instance_tokens = get_instance(name);

    let check_array_tokens = check_array_arguments(fmi_version, &function_name);
    let unknown_arm_tokens = unknown_value_reference_arm(fmi_version, field_type, &function_name);

    // FMI 3 has the independent variable, time, as a Float64 with value reference 0, which can
    // not be set. The standard requires Error.
    let has_time_variable = fmi_version == FmiVersion::Fmi3 && field_type == "f64";

    let time_variable_tokens = if has_time_variable {
        quote! {
            0 => return fmu_instance.logger.error(format_args!(
                "{}: the independent variable time can not be set", #function_name
            )),
        }
    } else {
        quote! {}
    };

    if filtered_fields.is_empty() && !has_time_variable {
        let body = no_variables_body(fmi_version, field_type, &Access::Set);

        quote! {
            #function_signature {
                #body
            }
        }
    } else {
        let field_names = filtered_fields.iter().map(|field| &field.name);
        let field_value_references = filtered_fields.iter().map(|field| field.value_reference);

        // The code that reads the value from the array. Takes the variable name, which is used in
        // error messages.
        let set_value_at_index = |variable_name: &str| match field_type.to_string().as_str() {
            "String" => {
                quote! {
                    let c_str_ptr = *values.add(i);

                    if c_str_ptr.is_null() {
                        return fmu_instance.logger.error(format_args!(
                            "{}: the value for {} is NULL", #function_name, #variable_name
                        ));
                    }

                    let value: String = ffi::CStr::from_ptr(c_str_ptr).to_string_lossy().into_owned();
                }
            },
            "bool" if fmi_version == FmiVersion::Fmi2 => {
                quote! {
                    let value = *values.add(i) != 0;
                }
            },
            _ => {
                quote! {
                    let value = *values.add(i);
                }
            }
        };

        let set_value_tokens = filtered_fields.iter()
            .map(|field| set_value_at_index(&field.name.to_string()));

        // The user struct is not used if the only variable is the time
        let unused_instance_tokens = if filtered_fields.is_empty() {
            quote! { let _ = &instance; }
        } else {
            quote! {}
        };

        quote! {
            #function_signature {
                unsafe {
                    #instance_tokens;

                    #check_array_tokens

                    #unused_instance_tokens

                    for i in 0..n_value_references {
                        let input_value_reference = *value_references.add(i) as usize;

                        match input_value_reference {
                            #time_variable_tokens
                            #(
                                #field_value_references => {
                                    #set_value_tokens

                                    instance.#field_names = value;
                                }
                            )*
                            #unknown_arm_tokens
                        }
                    }
                }
                
                FmiStatus::Ok
            }
        }
    }
}