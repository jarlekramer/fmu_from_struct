//! This module contains the function to generate the model description file based on the fields of
//! the struct.

use std::env;
use std::fmt::Write;
use std::fs;
use std::path::PathBuf;

use proc_macro2::{Literal, TokenStream as TokenStream2};
use quote::quote;

use uuid::Uuid;

use super::field_information::{FieldInformation, Causality};
use super::fmi_version::FmiVersion;

/// Environment variable that the `cargo fmu-from-struct` subcommand uses to tell the macro where
/// the target directory is.
const TARGET_DIR_ENV_VAR: &str = "FMU_FROM_STRUCT_TARGET_DIR";

/// Returns the path where the model description is written: 
/// `<target_dir>/fmu/<crate_name>/modelDescription.xml`.
/// 
/// A proc macro is not told where the target directory is, so it is found in the following order:
/// 1. The `FMU_FROM_STRUCT_TARGET_DIR` environment variable, set by `cargo fmu-from-struct`
/// 2. The `CARGO_TARGET_DIR` environment variable, if set by the user
/// 3. The `target` folder in the current working directory. Cargo runs the compiler from the
///    workspace root (or the crate folder, for crates outside a workspace), so this is the default
///    target directory.
pub fn model_description_path() -> PathBuf {
    let current_dir = env::current_dir().unwrap_or_default();

    let target_dir = env::var_os(TARGET_DIR_ENV_VAR)
        .or_else(|| env::var_os("CARGO_TARGET_DIR"))
        .map(|dir| current_dir.join(dir))
        .unwrap_or_else(|| current_dir.join("target"));

    let crate_name = env::var("CARGO_CRATE_NAME").unwrap_or_else(|_| "unknown_crate".to_string());

    target_dir.join("fmu").join(crate_name).join("modelDescription.xml")
}

/// Marker placed in front of the model description that is embedded in the compiled library. The
/// `cargo fmu-from-struct` subcommand searches for this marker to extract the model description.
/// Must match the marker used in `cargo-fmu-from-struct`.
const EMBEDDED_MODEL_DESCRIPTION_MARKER: &str = "fmu_from_struct::model_description::begin\n";

/// Writes the model description to the file given by `model_description_path`, so that it can be
/// inspected by the user.
pub fn write_model_description(model_description: &str) -> std::io::Result<()> {
    let path = model_description_path();

    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }

    fs::write(path, model_description)
}

/// Generates a static that embeds the model description in the compiled library, so that the FMU
/// can be packaged with a model description that is guaranteed to match the library. Cargo does
/// not recompile a crate that is up to date, so the model description file can be from a build
/// with a different profile or different features than the library.
///
/// The static is exported, so that the linker does not remove it. The content is the marker, the
/// model description, and a NULL byte to mark the end.
pub fn impl_embedded_model_description(model_description: &str) -> TokenStream2 {
    let mut bytes: Vec<u8> = EMBEDDED_MODEL_DESCRIPTION_MARKER.as_bytes().to_vec();
    bytes.extend_from_slice(model_description.as_bytes());
    bytes.push(0);

    let length = bytes.len();
    let byte_string = Literal::byte_string(&bytes);

    quote! {
        #[no_mangle]
        #[doc(hidden)]
        pub static FMU_FROM_STRUCT_EMBEDDED_MODEL_DESCRIPTION: [u8; #length] = *#byte_string;
    }
}

/// The generated model description, together with the id used as `guid` (FMI 2) /
/// `instantiationToken` (FMI 3). The id is needed separately, as the generated `Instantiate`
/// function checks that the importer passes the same id.
pub struct ModelDescription {
    pub xml: String,
    pub id: String,
}

/// Generates a fmi model description based on the variables in the struct.
pub fn generate_model_description(
    fmi_version: FmiVersion,
    name: &str,
    fields: &Vec<FieldInformation>
) -> ModelDescription {
    let mut xml = String::new();

    let id_string = match fmi_version {
        FmiVersion::Fmi2 => "guid".to_string(),
        FmiVersion::Fmi3 => "instantiationToken".to_string(),
    };

    // ------------------------- Header ------------------------------------------------------------

    writeln!(xml, "<?xml version=\"1.0\" encoding=\"UTF-8\"?>").unwrap();
    writeln!(xml, "<fmiModelDescription").unwrap();
    writeln!(xml, "    fmiVersion=\"{}\"", fmi_version.to_model_description_string()).unwrap();
    writeln!(xml, "    modelName=\"{}\"", name).unwrap();
    writeln!(xml, "    description=\"to come\"").unwrap();
    writeln!(xml, "    generationTool=\"The fmu_from_struct macro for automatic fmi generation for rust structs\"").unwrap();
    writeln!(xml, "    {}=\"{}\"", id_string, ID_PLACEHOLDER).unwrap();
    writeln!(xml, ">").unwrap();

    // The do_step function accepts any time step, so variable step sizes are supported. The
    // standard defaults to false if the attribute is not set.
    write!(
        xml,
        "<CoSimulation\n    modelIdentifier=\"{}\"\n    canHandleVariableCommunicationStepSize=\"true\"/>\n",
        name
    ).unwrap();

    // ------------------------- LogCategories -----------------------------------------------------
    // Comes after the interface type and before the variables in both FMI versions

    writeln!(xml, "<LogCategories>").unwrap();

    for (category_name, category_description) in LOG_CATEGORIES {
        writeln!(
            xml,
            "    <Category name=\"{}\" description=\"{}\"/>",
            category_name,
            category_description
        ).unwrap();
    }

    write!(xml, "</LogCategories>\n\n").unwrap();

    // ------------------------- ModelVariables ----------------------------------------------------

    writeln!(xml, "<ModelVariables>").unwrap();

    if fmi_version == FmiVersion::Fmi3 {
        writeln!(xml, "    <Float64 name=\"time\" valueReference=\"0\" causality=\"independent\" variability=\"continuous\"/>").unwrap();
    }

    for field in fields {
        write!(xml, "{}", field.model_description_string(fmi_version)).unwrap();
    }

    write!(xml, "</ModelVariables>\n\n").unwrap();


    // ------------------------- ModelStructure ----------------------------------------------------
    writeln!(xml, "<ModelStructure>").unwrap();

    // FMI 2: <Unknown index="..."> refers to the 1-based index of the variable in
    // <ModelVariables>, not its valueReference. FMI 3: <Output valueReference="..."> uses the
    // valueReference. Collect both so each version can use the right one.
    let outputs: Vec<(usize, usize)> = fields.iter()
        .enumerate()
        .filter(|(_, field)| field.causality == Causality::Output)
        .map(|(index, field)| (index + 1, field.value_reference))
        .collect();

    match fmi_version {
        FmiVersion::Fmi2 => {
            writeln!(xml, "    <Outputs>").unwrap();
            for (index, _) in &outputs {
                writeln!(
                    xml,
                    "        <Unknown index=\"{}\"/>",
                    index,
                ).unwrap();
            }
            writeln!(xml, "    </Outputs>").unwrap();

            writeln!(xml, "   <InitialUnknowns>").unwrap();
            for (index, _) in &outputs {
                writeln!(
                    xml,
                    "        <Unknown index=\"{}\"/>",
                    index,
                ).unwrap();
            }
            writeln!(xml, "   </InitialUnknowns>").unwrap();
        },
        FmiVersion::Fmi3 => {
            for (_, value_reference) in &outputs {
                writeln!(
                    xml,
                    "        <Output valueReference=\"{}\"/>",
                    value_reference,
                ).unwrap();
            }

            for (_, value_reference) in &outputs {
                writeln!(
                    xml,
                    "        <InitialUnknown valueReference=\"{}\"/>",
                    value_reference,
                ).unwrap();
            }
        }
    }

    write!(xml, "</ModelStructure>\n\n").unwrap();

    // ------------------------- End ---------------------------------------------------------------

    writeln!(xml, "</fmiModelDescription>").unwrap();

    // The id is computed from the content of the model description, so that it only changes when
    // the model changes. This makes it possible to compare model descriptions from different
    // builds, e.g., for different platforms, and to check that they belong to the same model.
    let id = Uuid::new_v5(&ID_NAMESPACE, xml.as_bytes()).to_string();

    ModelDescription {
        xml: xml.replace(ID_PLACEHOLDER, &id),
        id,
    }
}

/// The log categories of the FMU, as (name, description). Must match `LogCategory` in
/// `fmu_from_struct`, which this crate can not depend on. The test crates in `test_fmus` check that
/// they are the same. The descriptions are written to the XML as they are, so they must not
/// contain characters that need escaping.
const LOG_CATEGORIES: [(&str, &str); 2] = [
    ("logStatusDiscard", "Log messages when returning Discard status from any function."),
    ("logStatusError", "Log messages when returning Error status from any function."),
];

/// Placeholder for the guid / instantiationToken, replaced when the rest of the model description
/// is generated.
const ID_PLACEHOLDER: &str = "__FMU_FROM_STRUCT_ID__";

/// Namespace for the name-based (version 5) UUIDs generated from the model description. The value
/// is arbitrary, but must never change, as that would change the id of every model.
const ID_NAMESPACE: Uuid = Uuid::from_u128(0x6f3c_8a1e_2b4d_4e7f_9a10_c5d2_e8b3_f417);

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field_information::Causality;

    fn field(name: &str, field_type: &str, causality: Causality, value_reference: usize) -> FieldInformation {
        FieldInformation {
            name: syn::Ident::new(name, proc_macro2::Span::call_site()),
            field_type: syn::Ident::new(field_type, proc_macro2::Span::call_site()),
            causality,
            value_reference,
            start_value_string: None,
        }
    }

    fn id(model_description: &str) -> String {
        let start = model_description.find("guid=\"")
            .or_else(|| model_description.find("instantiationToken=\""))
            .unwrap();
        let rest = &model_description[start..];
        let value_start = rest.find('"').unwrap() + 1;
        let value_end = value_start + rest[value_start..].find('"').unwrap();

        rest[value_start..value_end].to_string()
    }

    #[test]
    fn log_categories_come_before_the_variables() {
        let fields = vec![field("mass", "f64", Causality::Parameter, 1)];

        for fmi_version in [FmiVersion::Fmi2, FmiVersion::Fmi3] {
            let xml = generate_model_description(fmi_version, "Spring", &fields).xml;

            let co_simulation = xml.find("<CoSimulation").unwrap();
            let log_categories = xml.find("<LogCategories>").unwrap();
            let model_variables = xml.find("<ModelVariables>").unwrap();

            assert!(co_simulation < log_categories && log_categories < model_variables);

            for (name, _) in LOG_CATEGORIES {
                assert!(xml.contains(&format!("<Category name=\"{name}\"")));
            }
        }
    }

    #[test]
    fn id_depends_only_on_content() {
        let fields = vec![
            field("mass", "f64", Causality::Parameter, 1),
            field("position", "f64", Causality::Output, 2),
        ];

        let first_description = generate_model_description(FmiVersion::Fmi2, "Spring", &fields);
        let first = first_description.xml;
        let second = generate_model_description(FmiVersion::Fmi2, "Spring", &fields).xml;

        // Same model gives the same model description, including the id
        assert_eq!(first, second);
        assert!(!first.contains(ID_PLACEHOLDER));
        assert!(Uuid::parse_str(&id(&first)).is_ok());
        assert_eq!(id(&first), first_description.id);

        // A different model gives a different id
        let mut changed_fields = fields.clone();
        changed_fields[1].causality = Causality::Input;
        let changed = generate_model_description(FmiVersion::Fmi2, "Spring", &changed_fields).xml;
        assert_ne!(id(&first), id(&changed));

        let fmi3 = generate_model_description(FmiVersion::Fmi3, "Spring", &fields).xml;
        assert_ne!(id(&first), id(&fmi3));
    }
}
