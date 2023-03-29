use crate::pipeline::{AsBufferSend, BufferSendRaw};

pub mod buffer_vec;

/// Something that has a fixed size (ie. not a vec)
pub trait AsRawData<T: RawData>: AsBufferSend<T> + Clone {

}

pub trait RawData: Default + Clone + Copy + Sized + BufferSendRaw {

}