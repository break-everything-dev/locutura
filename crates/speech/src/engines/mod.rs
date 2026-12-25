//! The engines.

pub(crate) mod chotu;
pub(crate) mod phonon;
pub(crate) mod system;
mod trim;

use locutura_onnx::{
    OnnxError,
    ort::{
        memory::Allocator,
        value::{DynValue, Tensor},
    },
};

/// Numbers for a network.
fn tensor(shape: &[usize], numbers: Vec<f32>) -> Result<DynValue, OnnxError> {
    Ok(Tensor::from_array((shape.to_vec(), numbers))?.into_dyn())
}

/// Whole numbers for a network.
fn integers(shape: &[usize], numbers: Vec<i64>) -> Result<DynValue, OnnxError> {
    if numbers.is_empty() {
        return Ok(Tensor::<i64>::new(&Allocator::default(), shape.to_vec())?.into_dyn());
    }
    Ok(Tensor::from_array((shape.to_vec(), numbers))?.into_dyn())
}

/// Nothing but zeros, or nothing at all if a side has no length: that is how a network is told that it is
/// given nothing.
fn zeros(shape: &[usize]) -> Result<DynValue, OnnxError> {
    let count = shape.iter().product();
    if count == 0 {
        return Ok(Tensor::<f32>::new(&Allocator::default(), shape.to_vec())?.into_dyn());
    }
    tensor(shape, vec![0.0; count])
}
