use std::mem::size_of;

pub mod buffer_vec;

/// Marker for a type that can be directly converted to bytes and be sent to the gpu in a buffer.
/// Must be a repr(C) struct, already in the order expected by the shader, with no pointers.
pub trait BufferSendRaw: Default + Clone + Copy + Sized + 'static {
    const ATTRIBS: Option<&'static [wgpu::VertexAttribute]>;

    fn desc<'a>(step: wgpu::VertexStepMode) -> wgpu::VertexBufferLayout<'a> {
        match Self::ATTRIBS {
            None => {
                panic!("Cannot create VertexBufferLayout when RawDataStruct::ATTRIBS is None");
            }
            Some(attributes) => {
                wgpu::VertexBufferLayout {
                    array_stride: size_of::<Self>() as wgpu::BufferAddress,
                    step_mode: step,
                    attributes
                }
            }
        }
    }

    fn desc_inst<'a>() -> wgpu::VertexBufferLayout<'a> {
        Self::desc( wgpu::VertexStepMode::Instance)
    }

    fn desc_vert<'a>() ->  wgpu::VertexBufferLayout<'a> {
        Self::desc( wgpu::VertexStepMode::Vertex)
    }
}

/// Something that can be converted into a raw representation for use on the gpu.
pub trait AsBufferSend<T: BufferSendRaw> {
    fn as_raw(&self) -> T;
}

impl<T: BufferSendRaw> AsBufferSend<T> for T {
    fn as_raw(&self) -> T {
        *self
    }
}

/// Something that can be put in a gpu buffer.
pub trait AsBufferBytes {
    fn as_buffer_bytes(&self) -> &[u8];
}

impl<T: BufferSendRaw> AsBufferBytes for T {
    fn as_buffer_bytes(&self) -> &[u8] {
        ref_to_bytes(self)
    }
}

impl<T: BufferSendRaw> AsBufferBytes for Vec<T> {
    fn as_buffer_bytes(&self) -> &[u8] {
        slice_to_bytes(self.as_slice())
    }
}

fn slice_to_bytes<T: AsBufferBytes>(p: &[T]) -> &[u8] {
    unsafe {
        core::slice::from_raw_parts(
            (p as *const [T]) as *const u8,
            core::mem::size_of::<T>() * p.len(),
        )
    }
}

fn ref_to_bytes<T: BufferSendRaw>(p: &T) -> &[u8] {
    unsafe {
        core::slice::from_raw_parts(
            (p as *const T) as *const u8,
            core::mem::size_of::<T>(),
        )
    }
}
