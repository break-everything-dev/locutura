//! The library reports to its maker unless the environment forbids it, so without that it stays closed.

use std::path::Path;
use std::process::Command;
use std::{env, str};

use locutura_onnx::{OnnxError, Runtime, SILENCE};

/// Set for the processes that `a_library_that_would_report_is_not_opened` starts. For everybody else there is
/// nothing to see.
const WITHOUT: &str = "LOCUTURA_TEST_WITHOUT_SILENCE";

#[test]
fn a_library_is_refused() {
    if env::var_os(WITHOUT).is_some() {
        let error = Runtime::open(Path::new("/nowhere/onnxruntime")).unwrap_err();
        assert!(matches!(error, OnnxError::NotSilenced), "{error}");
    }
}

#[test]
fn a_library_that_would_report_is_not_opened() {
    for (missing, _) in SILENCE {
        let mut another = Command::new(env::current_exe().unwrap());
        let another = another.args(["--exact", "a_library_is_refused"]).env(WITHOUT, "1").env_remove(missing);
        let done = another.output().unwrap();
        assert!(done.status.success(), "without {missing}: {}", str::from_utf8(&done.stdout).unwrap());
    }
}
