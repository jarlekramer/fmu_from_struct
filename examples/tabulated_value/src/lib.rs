//! Example of an FMU that reads a table from a CSV file, packaged in the `resources` folder of the
//! FMU, and outputs a value interpolated from the table at the current time.
//!
//! The example shows how to:
//! - use files that are packaged with the FMU, through the resource path given to
//!   `exit_initialization_mode`
//! - set up internal state from the parameters and files before the simulation starts
//! - report errors, e.g., a missing or invalid file, to the importer instead of panicking

use std::path::Path;

use fmu_from_struct::prelude::*;
use serde::Deserialize;

// Ensure only one version is selected
#[cfg(all(feature = "fmi2", feature = "fmi3"))]
compile_error!("Features 'fmi2' and 'fmi3' are mutually exclusive. Please select only one.");

/// One row in the CSV file. The file must have a header with the column names `time` and `value`.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Record {
    time: f64,
    value: f64,
}

#[derive(Fmu, Debug, Clone)]
#[cfg_attr(feature = "fmi2", fmu_from_struct(fmi_version = 2))]
#[cfg_attr(feature = "fmi3", fmu_from_struct(fmi_version = 3))]
pub struct TabulatedValue {
    #[fmu_from_struct(parameter)]
    #[fmu_from_struct(start_value = "value.csv")]
    /// The CSV file with the table. A relative path is relative to the `resources` folder of the
    /// FMU, so the default is the file that is packaged with the FMU. An absolute path can be used
    /// to read a file outside the FMU instead.
    pub file_name: String,
    #[fmu_from_struct(output)]
    /// The value from the table, linearly interpolated at the current time. Outside the time range
    /// of the table, the first or last value is used.
    pub value: f64,

    /// The table, read from the file in `exit_initialization_mode`. Private fields are not FMI
    /// variables, and are used for internal state.
    time_data: Vec<f64>,
    value_data: Vec<f64>,
}

impl FmuFunctions for TabulatedValue {
    /// Reads the table from the file, after the importer has set the parameters.
    ///
    /// The path to the `resources` folder comes from the importer, at instantiation, and is passed
    /// here in `context.instance`. Errors, e.g., if the file does not exist, make the
    /// initialization fail, and the importer gets the status `Error`.
    fn exit_initialization_mode(&mut self, context: &InitializationContext) -> Result<(), FmuError> {
        // `join` keeps an absolute file name as it is
        let file_path = context.instance.resource_path.join(&self.file_name);

        (self.time_data, self.value_data) = read_table(&file_path)?;

        // The output at the start time, which the importer can read before the first step
        self.set_output(context.experiment.start_time);

        Ok(())
    }

    /// Sets the output at the end of the step, i.e., at the time of the next communication point,
    /// so that the output and the time of the importer match after the step.
    fn do_step(&mut self, current_time: f64, time_step: f64) -> Result<StepOutcome, FmuError> {
        self.set_output(current_time + time_step);

        Ok(StepOutcome::Continue)
    }
}

impl TabulatedValue {
    fn set_output(&mut self, time: f64) {
        self.value = linear_interpolation(time, &self.time_data, &self.value_data);
    }
}

/// Reads the time and value columns from the CSV file, and checks that the table can be used for
/// interpolation. The errors include the file path, as the message is otherwise hard to place.
fn read_table(file_path: &Path) -> Result<(Vec<f64>, Vec<f64>), FmuError> {
    let mut reader = csv::Reader::from_path(file_path)
        .map_err(|error| format!("Could not open {}: {}", file_path.display(), error))?;

    let mut time_data = Vec::new();
    let mut value_data = Vec::new();

    for result in reader.deserialize() {
        let record: Record = result
            .map_err(|error| format!("Invalid row in {}: {}", file_path.display(), error))?;

        if let Some(&previous_time) = time_data.last() {
            if record.time <= previous_time {
                return Err(format!(
                    "The time must be increasing in {}, but {} comes after {}",
                    file_path.display(), record.time, previous_time
                ).into());
            }
        }

        time_data.push(record.time);
        value_data.push(record.value);
    }

    if time_data.is_empty() {
        return Err(format!("No rows in {}", file_path.display()).into());
    }

    Ok((time_data, value_data))
}

/// Linear interpolation in a table with increasing x values. Outside the range of the table, the
/// first or last y value is used.
fn linear_interpolation(x: f64, x_data: &[f64], y_data: &[f64]) -> f64 {
    // The index of the first x value that is larger than x
    let upper = x_data.partition_point(|&x_value| x_value <= x);

    if upper == 0 {
        return y_data[0];
    }

    if upper == x_data.len() {
        return y_data[x_data.len() - 1];
    }

    let lower = upper - 1;
    let fraction = (x - x_data[lower]) / (x_data[upper] - x_data[lower]);

    y_data[lower] + fraction * (y_data[upper] - y_data[lower])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interpolation_inside_and_outside_the_table() {
        let x_data = [0.0, 1.0, 3.0];
        let y_data = [0.0, 2.0, 0.0];

        assert_eq!(linear_interpolation(0.5, &x_data, &y_data), 1.0);
        assert_eq!(linear_interpolation(1.0, &x_data, &y_data), 2.0);
        assert_eq!(linear_interpolation(2.0, &x_data, &y_data), 1.0);
        assert_eq!(linear_interpolation(-1.0, &x_data, &y_data), 0.0);
        assert_eq!(linear_interpolation(5.0, &x_data, &y_data), 0.0);
    }

    #[test]
    fn reads_the_packaged_table() {
        let file_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("resources/value.csv");

        let (time_data, value_data) = read_table(&file_path).unwrap();

        assert_eq!(time_data.len(), value_data.len());
        assert_eq!(time_data[0], 0.0);
    }

    #[test]
    fn missing_file_gives_an_error() {
        assert!(read_table(Path::new("does_not_exist.csv")).is_err());
    }
}
