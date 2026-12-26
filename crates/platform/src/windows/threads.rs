//! Threads, processors and pixels.

use std::time::Duration;

use windows::Win32::{
    Foundation::{E_ACCESSDENIED, FILETIME},
    System::ProcessStatus::{GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS},
    System::Threading::{
        GetCurrentProcess, GetCurrentThread, GetProcessTimes, SetThreadInformation, SetThreadPriority,
        THREAD_POWER_THROTTLING_CURRENT_VERSION, THREAD_POWER_THROTTLING_EXECUTION_SPEED,
        THREAD_POWER_THROTTLING_STATE, THREAD_PRIORITY_BELOW_NORMAL, ThreadPowerThrottling,
    },
    UI::HiDpi::{DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, SetProcessDpiAwarenessContext},
};

use super::failed;
use crate::{PlatformError, Work};

/// Asks for real pixels on every screen.
pub fn set_up_process() -> Result<(), PlatformError> {
    // SAFETY: a call without pointers.
    match unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) } {
        // It can be said only once. Somebody has done so already: a manifest, or Qt.
        Err(error) if error.code() == E_ACCESSDENIED => Ok(()),
        result => result.map_err(failed("Asking for real pixels")),
    }
}

/// Whether the environment may be changed: Windows guards it with a lock of its own, so always.
pub const fn environment_is_ours() -> bool {
    true
}

/// Lowers the priority of the calling thread by one step, below that of the game.
///
/// For work in the background it also asks for "EcoQoS": Windows 11 then runs the thread on the cores that
/// save power and does not raise the clock for it. For punctual work it asks for the opposite; otherwise
/// Windows would take the lower priority of a program without a window as a hint that it may be slow.
/// Windows 10 knows the request and mostly ignores it.
pub fn step_back(work: Work) -> Result<(), PlatformError> {
    let state = THREAD_POWER_THROTTLING_STATE {
        Version: THREAD_POWER_THROTTLING_CURRENT_VERSION,
        ControlMask: THREAD_POWER_THROTTLING_EXECUTION_SPEED,
        StateMask: if work == Work::Background { THREAD_POWER_THROTTLING_EXECUTION_SPEED } else { 0 },
    };
    // SAFETY: the handle of the calling thread is always valid, and the structure is local and of the size
    // that is named.
    unsafe {
        let thread = GetCurrentThread();
        SetThreadPriority(thread, THREAD_PRIORITY_BELOW_NORMAL)
            .map_err(failed("Giving the game more of the processor"))?;
        let size = size_of_val(&state) as u32;
        SetThreadInformation(thread, ThreadPowerThrottling, (&raw const state).cast(), size)
            .map_err(failed("Choosing the kind of processor core"))
    }
}

/// The time that the processor has spent on us, in our own code and in that of Windows.
pub fn processor_time() -> Result<Duration, PlatformError> {
    let [mut began, mut ended, mut system, mut own] = [FILETIME::default(); 4];
    // SAFETY: the handle of the calling process is always valid, and all pointers are to local variables.
    unsafe {
        GetProcessTimes(GetCurrentProcess(), &raw mut began, &raw mut ended, &raw mut system, &raw mut own)
    }
    .map_err(failed("Measuring the time of the processor"))?;
    let steps =
        [system, own].map(|time| u64::from(time.dwHighDateTime) << 32 | u64::from(time.dwLowDateTime));
    Ok(Duration::from_nanos(steps.iter().sum::<u64>() * 100))
}

/// What of our memory is really in the memory of the computer.
pub fn memory_in_use() -> Result<u64, PlatformError> {
    let size = size_of::<PROCESS_MEMORY_COUNTERS>() as u32;
    let mut counters = PROCESS_MEMORY_COUNTERS { cb: size, ..Default::default() };
    // SAFETY: the handle of the calling process is always valid, and the structure says how large it is.
    unsafe { GetProcessMemoryInfo(GetCurrentProcess(), &raw mut counters, size) }
        .map_err(failed("Measuring the memory"))?;
    Ok(counters.WorkingSetSize as u64)
}

#[cfg(test)]
mod tests {
    use windows::Win32::System::Threading::GetThreadPriority;

    use super::*;

    #[test]
    fn a_thread_gives_way() {
        let priority = |work| {
            let thread = std::thread::spawn(move || {
                step_back(work).unwrap();
                // SAFETY: the handle of the calling thread is always valid.
                unsafe { GetThreadPriority(GetCurrentThread()) }
            });
            thread.join().unwrap()
        };
        assert_eq!(priority(Work::Punctual), THREAD_PRIORITY_BELOW_NORMAL.0);
        assert_eq!(priority(Work::Background), THREAD_PRIORITY_BELOW_NORMAL.0);
    }

    #[test]
    fn real_pixels_can_be_asked_for_twice() {
        set_up_process().unwrap();
        set_up_process().unwrap();
    }
}
