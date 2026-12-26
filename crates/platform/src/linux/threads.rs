//! Threads and processors.

use std::time::Duration;

use rustix::{
    process::setpriority_process,
    time::{ClockId, clock_gettime},
};

use crate::{PlatformError, Work};

/// Asks the C library to give memory back that nobody uses.
///
/// Usually it keeps a store for each thread. Ours take a lot now and then and little otherwise, so these
/// stores would hold 60 MB for nothing. Pixels need no preparation: X11 has always counted in real ones.
#[expect(clippy::unnecessary_wraps, reason = "every system has the same functions, and others can fail")]
pub fn set_up_process() -> Result<(), PlatformError> {
    #[cfg(target_env = "gnu")]
    // SAFETY: calls without pointers. If the library does not know a setting, it does nothing.
    unsafe {
        libc::mallopt(libc::M_ARENA_MAX, 1);
        libc::mallopt(libc::M_TRIM_THRESHOLD, 128 * 1024);
    }
    Ok(())
}

/// Whether the environment may be changed: the C library hands it out without a lock, so only while there is no
/// other thread that could be reading it.
pub fn environment_is_ours() -> bool {
    std::fs::read_dir("/proc/self/task").is_ok_and(|threads| threads.count() == 1)
}

/// Makes the calling thread "nice" by 5 for punctual work and by 10 for work in the background. When all
/// cores are busy, a thread of a game then gets about 3 or 9 times as much of a core as ours. When there is
/// room, ours is not slowed down.
pub fn step_back(work: Work) -> Result<(), PlatformError> {
    let nice = match work {
        Work::Punctual => 5,
        Work::Background => 10,
    };
    // Linux has no "process" here: the number 0, or nothing, stands for the calling thread.
    setpriority_process(None, nice).map_err(|why| PlatformError::System {
        what: "Giving the game more of the processor",
        why: why.to_string(),
    })
}

/// The time that the processor has spent on us, in our own code and in the kernel.
#[expect(clippy::unnecessary_wraps, reason = "every system has the same functions, and others can fail")]
pub fn processor_time() -> Result<Duration, PlatformError> {
    let time = clock_gettime(ClockId::ProcessCPUTime);
    Ok(Duration::new(time.tv_sec as u64, time.tv_nsec as u32))
}

/// What of our memory is really in the memory of the computer.
pub fn memory_in_use() -> Result<u64, PlatformError> {
    let failed = |why: String| PlatformError::System { what: "Measuring the memory", why };
    let about = std::fs::read_to_string("/proc/self/status").map_err(|error| failed(error.to_string()))?;
    let line = about.lines().find_map(|line| line.strip_prefix("VmRSS:"));
    let kilobytes = line.and_then(|rest| rest.split_whitespace().next()?.parse::<u64>().ok());
    kilobytes.map(|count| count * 1024).ok_or_else(|| failed("the system does not say".to_owned()))
}

#[cfg(test)]
mod tests {
    use rustix::process::getpriority_process;

    use super::*;

    #[test]
    fn a_thread_gives_way_and_its_neighbours_do_not() {
        let nice = |work| {
            let thread = std::thread::spawn(move || {
                step_back(work).unwrap();
                getpriority_process(None).unwrap()
            });
            thread.join().unwrap()
        };
        let before = getpriority_process(None).unwrap();
        assert!(nice(Work::Punctual) < nice(Work::Background));
        assert_eq!(getpriority_process(None).unwrap(), before);
    }
}
