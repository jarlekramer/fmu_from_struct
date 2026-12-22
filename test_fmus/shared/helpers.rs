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

// ------------------------------- Recording logger ------------------------------------------------

use std::cell::RefCell;
use std::ffi::{c_char, c_void, CStr};

use fmu_from_struct::prelude::{fmi2CallbackFunctions, fmi2CallbackLogger, FmiStatus};

/// A message logged by the FMU
#[derive(Debug, Clone, PartialEq)]
pub struct LogRecord {
    pub status: FmiStatus,
    pub category: String,
    pub message: String,
    /// The instance name, which is only passed to the logger in FMI 2
    pub instance_name: Option<String>,
}

/// The messages logged by an FMU instance. The environment pointer given to the FMU points to it,
/// so it must not be moved while the instance is alive, e.g., by keeping it in a `Box`.
#[derive(Default)]
pub struct Log(RefCell<Vec<LogRecord>>);

impl Log {
    /// The environment pointer to give to the instantiate function
    pub fn environment(&self) -> *mut c_void {
        std::ptr::from_ref(self).cast_mut().cast()
    }

    pub fn records(&self) -> Vec<LogRecord> {
        self.0.borrow().clone()
    }

    pub fn messages(&self) -> Vec<String> {
        self.0.borrow().iter().map(|record| record.message.clone()).collect()
    }

    pub fn clear(&self) {
        self.0.borrow_mut().clear();
    }

    /// The FMI 2 callback functions, with a logger that records the messages in this log
    pub fn fmi2_callbacks(&self) -> fmi2CallbackFunctions {
        // The FMI 2 logger is C-variadic, which can not be defined in stable Rust. `record_fmi2`
        // has the five fixed arguments, and is cast to the variadic type. This works, as the FMU
        // never passes variadic arguments.
        let logger = unsafe {
            std::mem::transmute::<
                extern "C" fn(*mut c_void, *const c_char, FmiStatus, *const c_char, *const c_char),
                fmi2CallbackLogger,
            >(record_fmi2)
        };

        fmi2CallbackFunctions {
            logger: Some(logger),
            allocate_memory: None,
            free_memory: None,
            step_finished: None,
            component_environment: self.environment(),
        }
    }

    /// The FMI 3 log message callback, which records the messages in the log given as the instance
    /// environment
    pub fn fmi3_callback() -> fmu_from_struct::prelude::fmi3LogMessageCallback {
        record_fmi3
    }

    fn push(environment: *mut c_void, record: LogRecord) {
        let log = unsafe { &*environment.cast::<Log>() };
        log.0.borrow_mut().push(record);
    }
}

fn string_from_ptr(pointer: *const c_char) -> String {
    assert!(!pointer.is_null());
    unsafe { CStr::from_ptr(pointer) }.to_string_lossy().into_owned()
}

extern "C" fn record_fmi2(
    environment: *mut c_void,
    instance_name: *const c_char,
    status: FmiStatus,
    category: *const c_char,
    message: *const c_char,
) {
    Log::push(environment, LogRecord {
        status,
        category: string_from_ptr(category),
        message: string_from_ptr(message),
        instance_name: Some(string_from_ptr(instance_name)),
    });
}

extern "C" fn record_fmi3(
    environment: *mut c_void,
    status: FmiStatus,
    category: *const c_char,
    message: *const c_char,
) {
    Log::push(environment, LogRecord {
        status,
        category: string_from_ptr(category),
        message: string_from_ptr(message),
        instance_name: None,
    });
}

/// Checks that the log has exactly one message, with the given status, the category for the
/// status, and the message. Clears the log, so that the next check only sees new messages.
pub fn assert_logged(log: &Log, status: FmiStatus, message: &str) {
    let category = match status {
        FmiStatus::Discard => "logStatusDiscard",
        FmiStatus::Error => "logStatusError",
        _ => panic!("no log category for status {:?}", status),
    };

    let records = log.records();
    log.clear();

    assert_eq!(records.len(), 1, "expected one message, got {:?}", records);
    assert_eq!(records[0].message, message);
    assert_eq!(records[0].status, status);
    assert_eq!(records[0].category, category);
}
