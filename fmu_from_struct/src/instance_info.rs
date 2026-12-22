//! Information about the FMU instance that the importer gives at instantiation.

use std::ffi::{c_char, CStr};
use std::path::PathBuf;

#[derive(Debug, Default, Clone, PartialEq, Eq)]
#[non_exhaustive]
/// Information about the FMU instance, given by the importer when the instance is created. It is
/// passed to `FmuFunctions::exit_initialization_mode` as part of the `InitializationContext`.
///
/// Unlike the experiment setup, the values belong to the instance rather than to a single
/// simulation run, so they are the same after a `Reset`. The main use case is to load files from
/// the resources folder of the FMU.
///
/// The struct is `non_exhaustive`, so that more information can be added later without breaking
/// existing models. To create one, e.g., in tests, use `InstanceInfo::default()` and set the fields.
pub struct InstanceInfo {
    /// The name of the instance, given by the importer. Empty if the importer gives NULL.
    pub name: String,
    /// The path to the `resources` folder of the unzipped FMU. Empty if the importer gives NULL,
    /// which the FMI 3 standard allows if the importer does not provide the folder.
    pub resource_path: PathBuf,
}

impl InstanceInfo {
    #[doc(hidden)]
    /// Creates the instance information from the arguments that the importer gives to
    /// `fmi2Instantiate` / `fmi3InstantiateCoSimulation`. The format of the resource path depends
    /// on the FMI version:
    /// - FMI 2: a URI, typically on the form `file:///C:/path/to/resources` or
    ///   `file:///home/path/to/resources`, possibly with percent-encoded characters.
    /// - FMI 3: a plain path.
    ///
    /// NULL pointers result in an empty name and path.
    ///
    /// # Safety
    ///
    /// The pointers must be NULL or point to valid, NUL-terminated C strings.
    pub unsafe fn from_fmi_arguments(
        instance_name: *const c_char,
        resource_path: *const c_char,
        fmi_major_version: u32,
    ) -> Self {
        let name = if instance_name.is_null() {
            String::new()
        } else {
            unsafe { CStr::from_ptr(instance_name) }.to_string_lossy().into_owned()
        };

        let resource_path = if resource_path.is_null() {
            PathBuf::new()
        } else {
            let resource_path = unsafe { CStr::from_ptr(resource_path) }.to_string_lossy();

            if fmi_major_version == 2 {
                resource_path_from_uri(&resource_path)
            } else {
                PathBuf::from(resource_path.into_owned())
            }
        };

        Self { name, resource_path }
    }
}

/// Converts a file URI to a `PathBuf`. Input that is not a file URI is interpreted as a plain path.
fn resource_path_from_uri(uri: &str) -> PathBuf {
    let path = if let Some(rest) = uri.strip_prefix("file://") {
        // Skip the authority, i.e., everything up to the first '/'. Usually empty or 'localhost'
        match rest.find('/') {
            Some(index) => &rest[index..],
            None => rest,
        }
    } else if let Some(rest) = uri.strip_prefix("file:") {
        rest
    } else {
        uri
    };

    let path = percent_decode(path);

    // Windows paths come on the form '/C:/path', where the first slash must be removed
    let bytes = path.as_bytes();
    let is_windows_drive_path = bytes.len() >= 3 &&
        bytes[0] == b'/' &&
        bytes[1].is_ascii_alphabetic() &&
        bytes[2] == b':';

    let path = if is_windows_drive_path {
        path[1..].to_string()
    } else {
        path
    };

    if cfg!(windows) {
        PathBuf::from(path.replace('/', "\\"))
    } else {
        PathBuf::from(path)
    }
}

/// Decodes percent-encoded characters in a URI, e.g., '%20' to ' '
fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut decoded: Vec<u8> = Vec::with_capacity(bytes.len());

    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            let hex = std::str::from_utf8(&bytes[i + 1..i + 3]).ok()
                .and_then(|s| u8::from_str_radix(s, 16).ok());

            if let Some(value) = hex {
                decoded.push(value);
                i += 3;
                continue;
            }
        }

        decoded.push(bytes[i]);
        i += 1;
    }

    String::from_utf8_lossy(&decoded).into_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn expected(path: &str) -> PathBuf {
        if cfg!(windows) {
            PathBuf::from(path.replace('/', "\\"))
        } else {
            PathBuf::from(path)
        }
    }

    #[test]
    fn windows_uri() {
        assert_eq!(
            resource_path_from_uri("file:///C:/temp/my%20fmu/resources"),
            expected("C:/temp/my fmu/resources")
        );
    }

    #[test]
    fn unix_uri() {
        assert_eq!(
            resource_path_from_uri("file:///home/user/resources"),
            expected("/home/user/resources")
        );
    }

    #[test]
    fn uri_with_localhost_and_short_form() {
        assert_eq!(
            resource_path_from_uri("file://localhost/home/user/resources"),
            expected("/home/user/resources")
        );
        assert_eq!(
            resource_path_from_uri("file:/C:/temp/resources"),
            expected("C:/temp/resources")
        );
    }

    #[test]
    fn from_fmi_arguments() {
        let name = c"instance";

        let fmi2 = unsafe {
            InstanceInfo::from_fmi_arguments(name.as_ptr(), c"file:///C:/my%20fmu/resources".as_ptr(), 2)
        };
        assert_eq!(fmi2.name, "instance");
        assert_eq!(fmi2.resource_path, expected("C:/my fmu/resources"));

        // FMI 3 gives a plain path, which is used as is
        let fmi3 = unsafe {
            InstanceInfo::from_fmi_arguments(name.as_ptr(), c"/home/my%20fmu/resources".as_ptr(), 3)
        };
        assert_eq!(fmi3.resource_path, PathBuf::from("/home/my%20fmu/resources"));

        let null = unsafe {
            InstanceInfo::from_fmi_arguments(std::ptr::null(), std::ptr::null(), 2)
        };
        assert_eq!(null, InstanceInfo::default());
    }

    #[test]
    fn invalid_percent_encoding_is_kept() {
        assert_eq!(percent_decode("a%2"), "a%2");
        assert_eq!(percent_decode("a%zz"), "a%zz");
        assert_eq!(percent_decode("a%41"), "aA");
    }
}
