//! The library itself. Needs one: `LOCUTURA_ONNXRUNTIME` says where it is.

use std::path::{Path, PathBuf};

use locutura_onnx::{OnnxError, Runtime};

#[test]
#[ignore = "needs ONNX Runtime"]
fn a_library_is_opened_once_and_shared() {
    let library = PathBuf::from(std::env::var_os("LOCUTURA_ONNXRUNTIME").unwrap());
    let first = Runtime::open(&library).unwrap();
    // Whoever comes second gets the same one, wherever they expected it.
    let second = Runtime::open(Path::new("/nowhere/onnxruntime")).unwrap();
    for runtime in [first, second] {
        let error = runtime.network(Path::new("/nowhere/network.onnx"), 1).unwrap_err();
        assert!(matches!(error, OnnxError::Network { .. }), "{error}");
    }
}
