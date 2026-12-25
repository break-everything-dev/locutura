//! Threads and processors.

use std::time::Duration;

use rustix::{
    process::setpriority_process,
    time::{ClockId, clock_gettime},
};

use crate::{PlatformError, Work};

/// There is nothing to prepare: X11 has always counted in real pixels.
#[expect(clippy::unnecessary_wraps, reason = "every system has the same functions, and others can fail")]
pub fn set_up_process() -> Result<(), PlatformError> {
    Ok(())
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
