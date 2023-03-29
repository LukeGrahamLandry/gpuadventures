use std::marker::PhantomData;
use std::mem::size_of;
use wgpu::{BindingResource, Buffer, BufferAddress, BufferBinding, BufferSize, BufferSlice, BufferUsages, CommandEncoderDescriptor, MapMode};
use crate::collections::{AsBufferBytes, AsBufferSend, BufferSendRaw};

use crate::window::WindowContext;

pub struct BufferVec<E: AsBufferSend<Raw>, Raw: BufferSendRaw> {
    data: Vec<E>,
    buffer: Buffer,
    buffer_capacity: usize,
    _phantom: PhantomData<Raw>
}

#[must_use]
pub enum PotentiallyResized {
    BufferResized,
    BufferNotResized
}

impl<E: AsBufferSend<Raw>, Raw: BufferSendRaw> BufferVec<E, Raw> {
    pub fn new(ctx: &mut WindowContext, data: Vec<E>, usages: BufferUsages) -> BufferVec<E, Raw> {
        let buffer_capacity = data.len().max(8);
        let extra = buffer_capacity - data.len();
        let initial_data = BufferVec::create_padded_raw_vec(&data, extra);

        // need to be able to write to the buffer.
        // would throw on the first push anyway but might as well give a better error message.
        debug_assert!(usages.contains(BufferUsages::COPY_DST));
        let buffer = ctx.buffer_init("arraylist", &initial_data, usages);

        BufferVec {
            data,
            buffer,
            buffer_capacity,
            _phantom: Default::default(),
        }
    }

    /// For use in a bind group.
    /// Since calling push may recreate the buffer to resize it, you cannot cache this result.
    /// You always need to recreate the bind group.
    pub fn as_entire_binding(&self) -> BindingResource {
        debug_assert!(!self.is_empty());
        BindingResource::Buffer(BufferBinding {
            buffer: &self.buffer,
            offset: 0,
            size: Some(BufferSize::new((self.len() * size_of::<Raw>()) as u64).unwrap()),
        })
    }

    /// For use as a vertex/index/instance buffer.
    /// Since calling push may recreate the buffer to resize it, you cannot cache this result.
    pub fn buffer_slice(&self) -> BufferSlice {
        let end = (self.len() * size_of::<Raw>()) as BufferAddress;
        self.buffer.slice(0..end)
    }

    pub fn clear(&mut self) {
        self.data.clear()
    }

    pub fn len(&self) -> usize {
        self.data.len()
    }

    pub fn is_empty(&self) -> bool {
        self.data.is_empty()
    }

    pub fn get(&self, i: usize) -> &E {
        &self.data[i]
    }

    pub fn get_all(&self) -> &[E] {
        &self.data
    }

    pub fn set(&mut self, ctx: &mut WindowContext, i: usize, x: E){
        self.data[i] = x;
        self.update_buffer_slot(ctx, i);
    }

    // doesn't shrink the buffer or zero the last slot
    pub fn remove(&mut self, ctx: &WindowContext, index: usize){
        self.data.remove(index);

        // rewrite everything past that index = shift everything left one
        for i in index..self.data.len() {
            self.update_buffer_slot(ctx, i);
        }
    }

    pub fn modify<F>(&mut self, ctx: &WindowContext, i: usize, action: F) where F: FnOnce(&mut E) {
        let x = &mut self.data[i];
        action(x);
        self.update_buffer_slot(ctx, i);
    }

    /// If there os no room in the buffer for the added element, a new larger buffer will be made.
    /// This means that any bind groups must be recreated if this function returns BufferResized.
    pub fn push(&mut self, ctx: &WindowContext, x: E) -> PotentiallyResized {
        let result = if self.data.len() >= self.buffer_capacity {
            self.grow_buffer(ctx);
            PotentiallyResized::BufferResized
        } else {
            PotentiallyResized::BufferNotResized
        };

        self.data.push(x);
        self.update_buffer_slot(ctx, self.data.len() - 1);
        result
    }

    fn update_buffer_slot(&self, ctx: &WindowContext, i: usize) {
        let offset = (i * size_of::<Raw>()) as BufferAddress;
        debug_assert!(offset < self.buffer.size());
        ctx.queue.write_buffer(&self.buffer, offset, self.data[i].as_raw().as_buffer_bytes());
    }

    fn grow_buffer(&mut self, ctx: &WindowContext) {
        // seems dumb that im duplicating the data and writing it on the cpu instead of asking the gpu to copy from the old buffer
        let initial_contents = BufferVec::create_padded_raw_vec(&self.data, self.buffer_capacity);
        let new_buffer = ctx.buffer_init("arraylist", &initial_contents, self.buffer.usage());
        self.buffer_capacity = initial_contents.len();
        // someone holding on to a bind group directly referencing our buffer after a resize is an error.
        // hopefully explicitly killing it here makes it more likely to crash earlier.
        self.buffer.destroy();
        self.buffer = new_buffer;
        debug_assert_eq!(self.buffer.size() as usize, self.buffer_capacity * size_of::<Raw>());
    }

    fn create_padded_raw_vec(data: &[E], extra: usize) -> Vec<Raw> {
        let mut empty_part = vec![Raw::default(); extra];
        let mut full_part: Vec<Raw> = data.iter().map(|e| e.as_raw()).collect();
        full_part.append(&mut empty_part);

        full_part
    }
}

pub(crate) mod tests {
    use std::time::Instant;
    use nalgebra::Vector4;
    use crate::collections::AsBufferBytes;
    use crate::render::{Instance, InstanceRaw};
    use super::*;

    pub(crate) fn buffer_array_push_remove_set(ctx: &mut WindowContext) {
        let mut list: BufferVec<Instance, InstanceRaw> = BufferVec::new(ctx, vec![], BufferUsages::COPY_SRC | BufferUsages::COPY_DST);

        assert_buffer_contents(&list, ctx);
        for i in 0..100 {
            let data = Instance {
                position: Vector4::new(-i as f32, i as f32, Instant::now().elapsed().as_secs_f32().round(), 1.0),
                ..Default::default()
            };
            let _ = list.push(ctx,data);
            assert_buffer_contents(&list, ctx);
        }

        for i in 0..10 {
            list.remove(ctx, i * 5);
            assert_buffer_contents(&list, ctx);
        }

        for i in 0..10 {
            let data = Instance {
                position: Vector4::new(i as f32, -(i as f32), Instant::now().elapsed().as_secs_f32().round(), 1.0),
                ..Default::default()
            };
            list.set(ctx, i * 5, data);
            assert_buffer_contents(&list, ctx);
        }
    }

    fn assert_buffer_contents<E: AsBufferSend<Raw>, Raw: BufferSendRaw>(list: &BufferVec<E, Raw>, ctx: &mut WindowContext){
        // the test needs to read data back from the buffer
        assert!(list.buffer.usage().contains(BufferUsages::COPY_SRC));

        // make sure we didnt massively fuck up
        assert_eq!(list.buffer.size() as usize, list.buffer_capacity * size_of::<Raw>());
        assert!(list.buffer_capacity >= list.data.len());

        // create a mappable buffer big enough to hold all our data
        let empty = vec![Raw::default(); list.data.len()];
        let temp_readable = ctx.buffer_init("arraylist", &empty, BufferUsages::COPY_DST | BufferUsages::MAP_READ);
        let copy_size = (list.data.len() * size_of::<Raw>()) as BufferAddress;

        // copy our data into the new buffer
        let mut encoder = ctx.device.create_command_encoder(&CommandEncoderDescriptor { label: Some("test buffer array list")});
        encoder.copy_buffer_to_buffer(&list.buffer, 0, &temp_readable, 0, copy_size);
        ctx.queue.submit(std::iter::once(encoder.finish()));

        // wait until the new buffer is readable on the cpu
        let temp_view = temp_readable.slice(..);
        temp_view.map_async(MapMode::Read, |_| {});
        ctx.device.poll(wgpu::Maintain::Wait);

        {
            // get the data out of the buffer
            let found = temp_view.get_mapped_range();
            let found = found.as_ref();

            // recompute the data we think should be there
            let expected: Vec<Raw> = list.data.iter().map(|e| e.as_raw()).collect();
            let expected = expected.as_buffer_bytes();

            // make sure contents matches
            assert_eq!(expected, found);
        }

        temp_readable.unmap();
    }
}
