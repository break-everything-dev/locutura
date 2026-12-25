//! Alone in its file, because a process that has opened the library once cannot fail to open it any more.

use std::path::Path;

use locutura_onnx::{OnnxError, Runtime};

#[test]
fn a_library_that_is_not_there_is_explained() {
    let error = Runtime::open(Path::new("/nowhere/onnxruntime")).unwrap_err();
    assert!(matches!(error, OnnxError::Library { .. }));
    let text = error.to_string();
    assert!(text.starts_with("ONNX Runtime could not be opened from "), "{text}");
    assert!(text.ends_with("Fetch it again in the settings."), "{text}");
}
