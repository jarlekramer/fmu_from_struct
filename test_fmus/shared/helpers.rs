//! Helpers for the tests in the `fmi2` and `fmi3` test crates. They read information from the
//! model description that is embedded in the library, so that the tests do not need to hard-code
//! value references or the guid / instantiation token.

#![allow(dead_code)]

/// Marker in front of the embedded model description. Must match the marker in
/// `fmu_from_struct_derive`.
const MARKER: &str = "fmu_from_struct::model_description::begin\n";

/// Returns the model description embedded in the library, given the exported static
/// `FMU_FROM_STRUCT_EMBEDDED_MODEL_DESCRIPTION`.
pub fn model_description(embedded: &'static [u8]) -> &'static str {
    let text = std::str::from_utf8(embedded).expect("model description is not UTF-8");

    text.strip_prefix(MARKER)
        .expect("missing marker in embedded model description")
        .trim_end_matches('\0')
}

/// Returns the value of the first attribute with the given name in the model description
pub fn attribute(model_description: &str, name: &str) -> String {
    let pattern = format!("{}=\"", name);
    let start = model_description.find(&pattern)
        .unwrap_or_else(|| panic!("attribute {} not found", name)) + pattern.len();
    let end = start + model_description[start..].find('"').unwrap();

    model_description[start..end].to_string()
}

/// Returns the value reference of the variable with the given name
pub fn value_reference(model_description: &str, name: &str) -> u32 {
    let pattern = format!("name=\"{}\"", name);
    let start = model_description.find(&pattern)
        .unwrap_or_else(|| panic!("variable {} not found", name));

    attribute(&model_description[start..], "valueReference").parse().unwrap()
}

/// Returns a C string, e.g., for instance names and string values
pub fn c_string(text: &str) -> std::ffi::CString {
    std::ffi::CString::new(text).unwrap()
}

/// Returns the log categories in the model description, as (name, description)
pub fn log_categories(model_description: &str) -> Vec<(String, String)> {
    let start = model_description.find("<LogCategories>").expect("missing LogCategories");
    let end = start + model_description[start..].find("</LogCategories>").unwrap();

    model_description[start..end]
        .split("<Category ")
        .skip(1)
        .map(|category| (attribute(category, "name"), attribute(category, "description")))
        .collect()
}

/// Checks that the log categories in the model description, which are written by the derive
/// macro, are the same as `LogCategory::ALL` in `fmu_from_struct`, which is used by the logger
pub fn assert_log_categories_match(model_description: &str) {
    let expected: Vec<(String, String)> = fmu_from_struct::LogCategory::ALL.iter()
        .map(|category| (category.name().to_string(), category.description().to_string()))
        .collect();

    assert_eq!(log_categories(model_description), expected);
}
