//! Logging through the callback function that the importer gives at instantiation.
//!
//! The FMU logs the reason for every status that is not `Ok`, as the standard requires. The
//! importer controls which log categories are enabled, with the `loggingOn` argument at
//! instantiation and with `SetDebugLogging`. Nothing is logged for a disabled category.

use std::any::Any;
use std::ffi::{c_char, c_void, CStr, CString};
use std::fmt;

use crate::fmi_types::common::FmiStatus;
use crate::fmi_types::fmi2::{fmi2CallbackFunctions, fmi2CallbackLogger};
use crate::fmi_types::fmi3::fmi3LogMessageCallback;

#[doc(hidden)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// The log categories of the FMU, which are listed in `<LogCategories>` in the model description.
/// Only the standardized categories for the statuses that the FMU actually returns are used.
///
/// The model description is written by the derive macro, which can not depend on this crate, so
/// the names and descriptions are repeated there. The test crates check that they match.
pub enum LogCategory {
    /// Messages when a function returns `Discard`
    StatusDiscard,
    /// Messages when a function returns `Error`
    StatusError,
}

impl LogCategory {
    /// All log categories, in the order they are listed in the model description
    pub const ALL: [LogCategory; 2] = [LogCategory::StatusDiscard, LogCategory::StatusError];

    /// The name of the category, as defined by the standard
    pub fn name(self) -> &'static str {
        match self {
            LogCategory::StatusDiscard => "logStatusDiscard",
            LogCategory::StatusError => "logStatusError",
        }
    }

    /// The description of the category in the model description
    pub fn description(self) -> &'static str {
        match self {
            LogCategory::StatusDiscard => "Log messages when returning Discard status from any function.",
            LogCategory::StatusError => "Log messages when returning Error status from any function.",
        }
    }

    /// The status of the messages in the category
    pub fn status(self) -> FmiStatus {
        match self {
            LogCategory::StatusDiscard => FmiStatus::Discard,
            LogCategory::StatusError => FmiStatus::Error,
        }
    }

    /// The name of the category as a C string, for the callback
    fn c_name(self) -> &'static CStr {
        match self {
            LogCategory::StatusDiscard => c"logStatusDiscard",
            LogCategory::StatusError => c"logStatusError",
        }
    }

    /// Finds the category with the given name
    pub fn from_name(name: &str) -> Option<LogCategory> {
        LogCategory::ALL.into_iter().find(|category| category.name() == name)
    }

    fn index(self) -> usize {
        self as usize
    }
}

/// The callback function from the importer, which has different signatures in FMI 2 and FMI 3
#[derive(Clone, Copy)]
enum Callback {
    Fmi2(fmi2CallbackLogger),
    Fmi3(fmi3LogMessageCallback),
}

#[doc(hidden)]
/// Logs messages through the callback function from the importer. It is stored in `FmuInstance`,
/// and is only intended to be used by the generated code.
///
/// Everything that is needed is copied from the arguments at instantiation, as the standard only
/// guarantees that the pointers given to the instantiate functions are valid during the call. The
/// exceptions are the callback function and the environment pointer, which the importer must keep
/// valid for the lifetime of the instance.
pub struct Logger {
    /// The callback function. `None` if the importer gives NULL, which means that nothing is logged.
    callback: Option<Callback>,
    /// The environment pointer from the importer, which is passed to every call of the callback
    environment: *mut c_void,
    /// The instance name, which is passed to the callback in FMI 2
    instance_name: CString,
    /// Whether each log category is enabled, indexed by `LogCategory::index`
    enabled: [bool; LogCategory::ALL.len()],
}

impl Default for Logger {
    /// A logger that never logs anything
    fn default() -> Self {
        Self {
            callback: None,
            environment: std::ptr::null_mut(),
            instance_name: CString::default(),
            enabled: [false; LogCategory::ALL.len()],
        }
    }
}

impl Logger {
    /// Creates the logger from the arguments to `fmi2Instantiate`. All log categories are enabled
    /// if `logging_on` is true, and disabled otherwise.
    ///
    /// # Safety
    ///
    /// `functions` must be NULL or point to a valid `fmi2CallbackFunctions`, and `instance_name`
    /// must be NULL or point to a valid, NUL-terminated C string.
    pub unsafe fn from_fmi2_arguments(
        functions: *const fmi2CallbackFunctions,
        instance_name: *const c_char,
        logging_on: bool,
    ) -> Self {
        let (callback, environment) = match unsafe { functions.as_ref() } {
            Some(functions) => (functions.logger.map(Callback::Fmi2), functions.component_environment),
            None => (None, std::ptr::null_mut()),
        };

        let instance_name = if instance_name.is_null() {
            CString::default()
        } else {
            unsafe { CStr::from_ptr(instance_name) }.to_owned()
        };

        Self {
            callback,
            environment,
            instance_name,
            enabled: [logging_on; LogCategory::ALL.len()],
        }
    }

    /// Creates the logger from the arguments to `fmi3InstantiateCoSimulation`. All log categories
    /// are enabled if `logging_on` is true, and disabled otherwise.
    pub fn from_fmi3_arguments(
        log_message: Option<fmi3LogMessageCallback>,
        instance_environment: *mut c_void,
        logging_on: bool,
    ) -> Self {
        Self {
            callback: log_message.map(Callback::Fmi3),
            environment: instance_environment,
            instance_name: CString::default(),
            enabled: [logging_on; LogCategory::ALL.len()],
        }
    }

    /// Returns true if messages in the category are logged, i.e., if the category is enabled and
    /// the importer has given a callback function
    pub fn is_enabled(&self, category: LogCategory) -> bool {
        self.callback.is_some() && self.enabled[category.index()]
    }

    /// Logs the message in the given category, with the status of the category. Does nothing if
    /// the category is disabled. The message is only formatted if it is logged.
    pub fn log(&self, category: LogCategory, message: fmt::Arguments) {
        let Some(callback) = self.callback else {
            return;
        };

        if !self.enabled[category.index()] {
            return;
        }

        let is_fmi2 = matches!(callback, Callback::Fmi2(_));
        let message = escape_message(&fmt::format(message), is_fmi2);
        let status = category.status();

        match callback {
            // The message is passed as the format string, with `%` escaped, so no variadic
            // arguments are needed
            Callback::Fmi2(callback) => unsafe {
                callback(
                    self.environment,
                    self.instance_name.as_ptr(),
                    status,
                    category.c_name().as_ptr(),
                    message.as_ptr(),
                );
            },
            Callback::Fmi3(callback) => {
                callback(self.environment, status, category.c_name().as_ptr(), message.as_ptr());
            },
        }
    }

    /// Logs the message with status `Error`, and returns `FmiStatus::Error`. Intended to be used
    /// as `return logger.error(format_args!(...))`.
    #[must_use = "the status should be returned to the importer"]
    pub fn error(&self, message: fmt::Arguments) -> FmiStatus {
        self.log(LogCategory::StatusError, message);

        FmiStatus::Error
    }

    /// Logs the message with status `Discard`, and returns `FmiStatus::Discard`.
    #[must_use = "the status should be returned to the importer"]
    pub fn discard(&self, message: fmt::Arguments) -> FmiStatus {
        self.log(LogCategory::StatusDiscard, message);

        FmiStatus::Discard
    }

    /// Implements `SetDebugLogging`: enables or disables the given log categories, or all
    /// categories if `n_categories` is 0. Returns `Error`, without changing anything, if
    /// `categories` is NULL while `n_categories` is not 0, or if a category is NULL or unknown.
    /// The `function_name` is used in the error messages.
    ///
    /// # Safety
    ///
    /// If `n_categories` is not 0, `categories` must be NULL or point to an array of
    /// `n_categories` pointers, which must each be NULL or point to a valid, NUL-terminated C
    /// string.
    pub unsafe fn set_debug_logging(
        &mut self,
        function_name: &str,
        logging_on: bool,
        n_categories: usize,
        categories: *const *const c_char,
    ) -> FmiStatus {
        if n_categories == 0 {
            self.enabled = [logging_on; LogCategory::ALL.len()];

            return FmiStatus::Ok;
        }

        if categories.is_null() {
            return self.error(format_args!(
                "{function_name}: the list of categories is NULL, but nCategories is {n_categories}"
            ));
        }

        let names = unsafe { std::slice::from_raw_parts(categories, n_categories) };

        // All names are checked before anything is changed, so that an error leaves the settings
        // as they were
        let mut selected = Vec::with_capacity(n_categories);

        for &name in names {
            if name.is_null() {
                return self.error(format_args!("{function_name}: a log category is NULL"));
            }

            let name = unsafe { CStr::from_ptr(name) }.to_string_lossy();

            match LogCategory::from_name(&name) {
                Some(category) => selected.push(category),
                None => {
                    let known: Vec<&str> = LogCategory::ALL.iter().map(|category| category.name()).collect();

                    return self.error(format_args!(
                        "{function_name}: unknown log category '{name}'. The log categories of the FMU are: {}",
                        known.join(", ")
                    ));
                },
            }
        }

        for category in selected {
            self.enabled[category.index()] = logging_on;
        }

        FmiStatus::Ok
    }
}

/// Prepares a message for the callback:
/// - `#` is escaped as `##`, as the standard uses `#` to refer to variables in messages
/// - FMI 2 only: `%` is escaped as `%%`, as the message is a `printf` format string
/// - NUL bytes, which can not be in a C string, are replaced with the replacement character
/// - trailing line breaks are removed, as the standard says that the message should not have them
fn escape_message(message: &str, is_fmi2: bool) -> CString {
    let message = message.trim_end_matches(['\n', '\r']);

    let mut escaped = String::with_capacity(message.len());

    for character in message.chars() {
        match character {
            '#' => escaped.push_str("##"),
            '%' if is_fmi2 => escaped.push_str("%%"),
            '\0' => escaped.push(char::REPLACEMENT_CHARACTER),
            _ => escaped.push(character),
        }
    }

    CString::new(escaped).expect("NUL bytes are replaced")
}

#[doc(hidden)]
/// Formats an error from the model, followed by the errors in its source chain, one per line
pub fn error_message(error: &(dyn std::error::Error + 'static)) -> String {
    let mut message = error.to_string();
    let mut source = error.source();

    while let Some(error) = source {
        message.push_str("\nCaused by: ");
        message.push_str(&error.to_string());

        source = error.source();
    }

    message
}

#[doc(hidden)]
/// Returns the message of a caught panic. Panics created with `panic!` have a `&str` or `String`
/// payload. Other payloads, e.g., from `std::panic::panic_any`, give a generic message.
pub fn panic_message(payload: &(dyn Any + Send)) -> &str {
    if let Some(message) = payload.downcast_ref::<&str>() {
        message
    } else if let Some(message) = payload.downcast_ref::<String>() {
        message
    } else {
        "the panic payload is not a string"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::cell::RefCell;

    /// A logged message: status, category, message, and the instance name in FMI 2
    type Record = (FmiStatus, String, String, Option<String>);

    fn string(pointer: *const c_char) -> String {
        unsafe { CStr::from_ptr(pointer) }.to_string_lossy().into_owned()
    }

    extern "C" fn record_fmi3(
        environment: *mut c_void,
        status: FmiStatus,
        category: *const c_char,
        message: *const c_char,
    ) {
        let log = unsafe { &*environment.cast::<RefCell<Vec<Record>>>() };
        log.borrow_mut().push((status, string(category), string(message), None));
    }

    /// The FMI 2 callback is C-variadic, which can not be defined in stable Rust. This function has
    /// the five fixed arguments, and is cast to the variadic type. This works because the logger
    /// never passes variadic arguments.
    extern "C" fn record_fmi2(
        environment: *mut c_void,
        instance_name: *const c_char,
        status: FmiStatus,
        category: *const c_char,
        message: *const c_char,
    ) {
        let log = unsafe { &*environment.cast::<RefCell<Vec<Record>>>() };
        log.borrow_mut().push((status, string(category), string(message), Some(string(instance_name))));
    }

    fn fmi2_logger(log: &RefCell<Vec<Record>>, logging_on: bool) -> Logger {
        let callback: fmi2CallbackLogger = unsafe {
            std::mem::transmute::<
                extern "C" fn(*mut c_void, *const c_char, FmiStatus, *const c_char, *const c_char),
                fmi2CallbackLogger,
            >(record_fmi2)
        };

        let functions = fmi2CallbackFunctions {
            logger: Some(callback),
            allocate_memory: None,
            free_memory: None,
            step_finished: None,
            component_environment: std::ptr::from_ref(log).cast_mut().cast(),
        };

        unsafe { Logger::from_fmi2_arguments(&functions, c"instance".as_ptr(), logging_on) }
    }

    fn fmi3_logger(log: &RefCell<Vec<Record>>, logging_on: bool) -> Logger {
        Logger::from_fmi3_arguments(Some(record_fmi3), std::ptr::from_ref(log).cast_mut().cast(), logging_on)
    }

    #[test]
    fn fmi2_messages_are_escaped_and_have_the_instance_name() {
        let log = RefCell::new(Vec::new());
        let logger = fmi2_logger(&log, true);

        assert_eq!(logger.error(format_args!("100% of #{}\n", 1)), FmiStatus::Error);

        assert_eq!(*log.borrow(), vec![(
            FmiStatus::Error,
            "logStatusError".to_string(),
            "100%% of ##1".to_string(),
            Some("instance".to_string()),
        )]);
    }

    #[test]
    fn fmi3_messages_escape_only_hash() {
        let log = RefCell::new(Vec::new());
        let logger = fmi3_logger(&log, true);

        assert_eq!(logger.discard(format_args!("100% of #1\r\n")), FmiStatus::Discard);

        assert_eq!(*log.borrow(), vec![(
            FmiStatus::Discard,
            "logStatusDiscard".to_string(),
            "100% of ##1".to_string(),
            None,
        )]);
    }

    #[test]
    fn nul_bytes_are_replaced() {
        assert_eq!(escape_message("a\0b", false).to_str().unwrap(), "a\u{FFFD}b");
    }

    #[test]
    fn nothing_is_logged_when_logging_is_off() {
        let log = RefCell::new(Vec::new());

        assert_eq!(fmi2_logger(&log, false).error(format_args!("message")), FmiStatus::Error);
        assert_eq!(fmi3_logger(&log, false).error(format_args!("message")), FmiStatus::Error);

        assert!(log.borrow().is_empty());
    }

    #[test]
    fn missing_callback_is_not_called() {
        let logger = Logger::from_fmi3_arguments(None, std::ptr::null_mut(), true);
        assert!(!logger.is_enabled(LogCategory::StatusError));
        assert_eq!(logger.error(format_args!("message")), FmiStatus::Error);

        let logger = unsafe { Logger::from_fmi2_arguments(std::ptr::null(), std::ptr::null(), true) };
        assert!(!logger.is_enabled(LogCategory::StatusError));
        assert_eq!(logger.error(format_args!("message")), FmiStatus::Error);
    }

    #[test]
    fn set_debug_logging_for_all_categories() {
        let log = RefCell::new(Vec::new());
        let mut logger = fmi3_logger(&log, false);

        let status = unsafe { logger.set_debug_logging("fmi3SetDebugLogging", true, 0, std::ptr::null()) };
        assert_eq!(status, FmiStatus::Ok);
        assert!(LogCategory::ALL.iter().all(|&category| logger.is_enabled(category)));

        let status = unsafe { logger.set_debug_logging("fmi3SetDebugLogging", false, 0, std::ptr::null()) };
        assert_eq!(status, FmiStatus::Ok);
        assert!(LogCategory::ALL.iter().all(|&category| !logger.is_enabled(category)));

        assert!(log.borrow().is_empty());
    }

    #[test]
    fn set_debug_logging_for_one_category() {
        let log = RefCell::new(Vec::new());
        let mut logger = fmi3_logger(&log, true);

        let categories = [c"logStatusDiscard".as_ptr()];
        let status = unsafe { logger.set_debug_logging("fmi3SetDebugLogging", false, 1, categories.as_ptr()) };

        assert_eq!(status, FmiStatus::Ok);
        assert!(!logger.is_enabled(LogCategory::StatusDiscard));
        assert!(logger.is_enabled(LogCategory::StatusError));
    }

    #[test]
    fn set_debug_logging_rejects_unknown_and_null_categories() {
        let log = RefCell::new(Vec::new());
        let mut logger = fmi2_logger(&log, true);

        // The valid first category is not changed, as the second one is unknown
        let categories = [c"logStatusDiscard".as_ptr(), c"logAll".as_ptr()];
        let status = unsafe { logger.set_debug_logging("fmi2SetDebugLogging", false, 2, categories.as_ptr()) };

        assert_eq!(status, FmiStatus::Error);
        assert!(logger.is_enabled(LogCategory::StatusDiscard));
        assert_eq!(
            log.borrow()[0].2,
            "fmi2SetDebugLogging: unknown log category 'logAll'. \
             The log categories of the FMU are: logStatusDiscard, logStatusError"
        );

        let categories = [std::ptr::null()];
        let status = unsafe { logger.set_debug_logging("fmi2SetDebugLogging", false, 1, categories.as_ptr()) };
        assert_eq!(status, FmiStatus::Error);

        let status = unsafe { logger.set_debug_logging("fmi2SetDebugLogging", false, 1, std::ptr::null()) };
        assert_eq!(status, FmiStatus::Error);

        assert_eq!(log.borrow().len(), 3);
        assert!(LogCategory::ALL.iter().all(|&category| logger.is_enabled(category)));
    }

    #[test]
    fn category_names() {
        for category in LogCategory::ALL {
            assert_eq!(LogCategory::from_name(category.name()), Some(category));
            assert_eq!(category.c_name().to_str().unwrap(), category.name());
        }

        assert_eq!(LogCategory::from_name("logEvents"), None);
    }

    #[derive(Debug)]
    struct TestError {
        message: &'static str,
        source: Option<Box<TestError>>,
    }

    impl fmt::Display for TestError {
        fn fmt(&self, formatter: &mut fmt::Formatter) -> fmt::Result {
            formatter.write_str(self.message)
        }
    }

    impl std::error::Error for TestError {
        fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
            self.source.as_deref().map(|error| error as _)
        }
    }

    #[test]
    fn error_message_includes_the_source_chain() {
        let error = TestError {
            message: "could not read the table",
            source: Some(Box::new(TestError {
                message: "file not found",
                source: None,
            })),
        };

        assert_eq!(error_message(&error), "could not read the table\nCaused by: file not found");

        let error: crate::FmuError = "plain message".into();
        assert_eq!(error_message(&*error), "plain message");
    }

    #[test]
    fn panic_messages() {
        let payload = std::panic::catch_unwind(|| panic!("static message")).unwrap_err();
        assert_eq!(panic_message(&*payload), "static message");

        let payload = std::panic::catch_unwind(|| panic!("formatted {}", 1)).unwrap_err();
        assert_eq!(panic_message(&*payload), "formatted 1");

        let payload = std::panic::catch_unwind(|| std::panic::panic_any(1)).unwrap_err();
        assert_eq!(panic_message(&*payload), "the panic payload is not a string");
    }
}
