'''
Example of how to run the TabulatedValue.fmu using fmpy. The FMU reads the table from the file
resources/value.csv, which is packaged in the FMU, and outputs the interpolated value.

Run with '--missing-file' to see what happens when the file does not exist: the FMU returns an
error from fmi2ExitInitializationMode, and the reason is printed by the logger in FMPy.
'''

from fmpy import read_model_description, extract
from fmpy.fmi2 import FMU2Slave

import csv
import shutil
import sys
from pathlib import Path
import matplotlib.pyplot as plt

EXAMPLE_FOLDER = Path(__file__).resolve().parent.parent

def find_fmu() -> Path:
    '''
    Returns the path to the TabulatedValue.fmu, built with 'cargo fmu-from-struct'. The release
    build is used if it exists, otherwise the debug build.
    '''
    fmu_folder = EXAMPLE_FOLDER / 'target' / 'fmu'

    for profile in ['release', 'debug']:
        fmu_path = fmu_folder / profile / 'TabulatedValue.fmu'

        if fmu_path.exists():
            return fmu_path

    raise FileNotFoundError(
        f"TabulatedValue.fmu not found in {fmu_folder / 'release'} or {fmu_folder / 'debug'}. "
        "Build it first by running 'cargo fmu-from-struct --release' (or 'cargo fmu-from-struct' "
        "for a debug build) in the tabulated_value folder."
    )

def read_table() -> tuple[list[float], list[float]]:
    '''
    Reads the table from the resources folder, to compare it with the output of the FMU
    '''
    with open(EXAMPLE_FOLDER / 'resources' / 'value.csv', newline='') as file:
        rows = list(csv.DictReader(file))

    return [float(row['time']) for row in rows], [float(row['value']) for row in rows]

if __name__ == '__main__':
    fmu_filename = str(find_fmu())

    print(f'Running {fmu_filename}')

    model_description = read_model_description(fmu_filename)

    vrs = {}
    for variable in model_description.modelVariables:
        vrs[variable.name] = variable.valueReference

    value_index = vrs['value']
    file_name_index = vrs['file_name']

    missing_file = '--missing-file' in sys.argv[1:]

    unzipdir = extract(fmu_filename)

    fmu = FMU2Slave(
        guid = model_description.guid,
        unzipDirectory = unzipdir,
        modelIdentifier = model_description.coSimulation.modelIdentifier,
        instanceName = 'tabulated_value1'
    )

    start_time = 0.0
    stop_time = 12.0
    step_size = 0.1

    # initialize. Logging is turned on, so that the reason for an error from the FMU is printed by
    # the default logger in FMPy. The file_name parameter is normally not set, so the FMU uses the
    # default, value.csv in the resources folder of the FMU.
    fmu.instantiate(loggingOn=True)
    fmu.setupExperiment(startTime=start_time, stopTime=stop_time)
    fmu.enterInitializationMode()

    if missing_file:
        fmu.setString([file_name_index], ['missing.csv'])

        try:
            fmu.exitInitializationMode()
        except Exception as error:
            print(f'The initialization failed, as expected: {error}')
        finally:
            fmu.freeInstance()
            shutil.rmtree(unzipdir, ignore_errors=True)

        sys.exit(0)

    fmu.exitInitializationMode()

    time = start_time

    time_array = [time]
    value_array = [fmu.getReal([value_index])[0]]

    # simulation loop. The number of steps is computed up front, so that the last step does not go
    # past the stop time due to floating point errors
    n_steps = round((stop_time - start_time) / step_size)

    for n in range(n_steps):
        fmu.doStep(
            currentCommunicationPoint = time,
            communicationStepSize = step_size
        )

        time = start_time + (n + 1) * step_size

        time_array.append(time)
        value_array.append(fmu.getReal([value_index])[0])

    fmu.terminate()
    fmu.freeInstance()

    # clean up
    shutil.rmtree(unzipdir, ignore_errors=True)

    # Plot the output together with the table. Outside the table, the last value is used
    table_time, table_value = read_table()

    plt.plot(time_array, value_array, label='FMU output')
    plt.plot(table_time, table_value, 'o', label='Table in resources/value.csv')
    plt.xlabel('Time')
    plt.legend()

    plt.show()
