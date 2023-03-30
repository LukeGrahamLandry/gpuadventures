use std::collections::HashSet;
use std::marker::PhantomData;
use std::mem::size_of;
use std::rc::Rc;

use wgpu::{BindingResource, Buffer, BufferAddress, BufferBinding, BufferSize, BufferSlice, BufferUsages, CommandEncoderDescriptor, MapMode};

use crate::collections::{AsBufferBytes, AsBufferSend, BufferSendRaw};
use crate::window::WindowContext;

pub struct BufferVec<E: AsBufferSend<Raw>, Raw: BufferSendRaw> {
    /// CPU side data. This is the source of truth.
    data: Vec<E>,
    /// GPU side data. Changes are batched and applied when update() is called.
    buffer: Buffer,
    /// The number of elements that would fit in the currently allocated buffer.
    /// This will be larger than len() to allow O(1) amortized push(x).
    buffer_capacity: usize,
    /// Indexes where a change has been made to the data but not written to the gpu buffer yet.
    dirty: HashSet<usize>,
    /// All entries after and including this index will be rewritten on update. Used for push and remove.
    reset_after_index: usize,

    ctx: Rc<WindowContext>,
    _phantom: PhantomData<Raw>
}

#[must_use]
pub enum BufferUpdateResult {
    SameSize,

    /// The number of valid items in the buffer changed.
    /// Bind groups should be remade to reference the valid slice of the buffer.
    SliceSizeChanged,

    /// The buffer ran out of space so a larger new one was created.
    /// Operations referring to the old buffer will likely panic.
    BufferPointerChanged,
}

impl BufferUpdateResult {
    /// Checks if you should remake cached bind groups.
    pub fn resized(&self) -> bool {
        match self {
            BufferUpdateResult::SliceSizeChanged
            | BufferUpdateResult::BufferPointerChanged => {true}
            BufferUpdateResult::SameSize => {false}
        }
    }
}

impl<E: AsBufferSend<Raw>, Raw: BufferSendRaw> BufferVec<E, Raw> {
    pub fn new(ctx: Rc<WindowContext>, data: Vec<E>, usages: BufferUsages) -> BufferVec<E, Raw> {
        let buffer_capacity = data.len().max(8);
        let extra = buffer_capacity - data.len();
        let initial_data = BufferVec::create_padded_raw_vec(&data, extra);

        // need to be able to write to the buffer.
        // would throw on the first push anyway but might as well give a better error message.
        debug_assert!(usages.contains(BufferUsages::COPY_DST));
        let buffer = ctx.buffer_init("arraylist", &initial_data, usages);

        BufferVec {
            ctx,
            reset_after_index: data.len(),
            data,
            buffer,
            buffer_capacity,
            dirty: Default::default(),
            _phantom: Default::default(),
        }
    }

    /// Must be called once every frame.
    /// Changes are buffered so an entry repeated changed in one frame will only copy the last state to the buffer.
    pub fn update(&mut self) -> BufferUpdateResult {
        if self.data.len() >= self.buffer_capacity {
            let needed = self.data.len() - self.reset_after_index;
            self.grow_buffer(needed.max(self.buffer_capacity));
            return BufferUpdateResult::BufferPointerChanged
        }

        // TODO: combine writes of consecutive slots?

        // rewrite anything to the right of reset_after_index
        for i in self.reset_after_index..self.data.len() {
            self.update_buffer_slot(i);
        }

        // rewrite any changed slots
        for i in self.dirty.iter() {
            // if its past reset_after_index, we already rewrote it, plus the index might be wrong because of removes
            if *i < self.reset_after_index {
                self.update_buffer_slot(*i);
            }
        }

        let resized = self.reset_after_index != self.data.len();
        self.reset_after_index = self.data.len();
        self.dirty.clear();

        if resized {
            BufferUpdateResult::SliceSizeChanged
        } else {
            BufferUpdateResult::SameSize
        }
    }

    /// For use in a bind group. Data will be available in the shader as an array<Raw> with the correct length.
    /// Be careful when caching across frames. You may need to recreate the bind group after calling update.
    pub fn as_entire_binding(&self) -> BindingResource {
        debug_assert!(!self.is_empty());
        debug_assert!(!self.is_dirty());  // didnt call update
        BindingResource::Buffer(BufferBinding {
            buffer: &self.buffer,
            offset: 0,
            size: Some(BufferSize::new((self.len() * size_of::<Raw>()) as u64).unwrap()),
        })
    }

    /// For use as a vertex/index/instance buffer.
    /// Be careful when caching across frames. You may need to recreate the slice after calling update.
    pub fn buffer_slice(&self) -> BufferSlice {
        debug_assert!(!self.is_dirty());  // didnt call update
        let end = (self.len() * size_of::<Raw>()) as BufferAddress;
        self.buffer.slice(0..end)
    }

    /// Note: the buffer capacity never shrinks so doing this does not free gpu memory.
    pub fn clear(&mut self) {
        self.data.clear();
        self.dirty.clear();
        self.reset_after_index = 0;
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

    pub fn set(&mut self, i: usize, x: E){
        self.data[i] = x;
        self.dirty.insert(i);
    }

    /// Check if there are pending changes that have not yet been applied to the buffer.
    fn is_dirty(&self) -> bool {
        // if we removed the last thing, it wouldn't count as being dirty but that's fine
        !self.dirty.is_empty() || self.reset_after_index != self.data.len()
    }

    // doesn't shrink the buffer or zero the last slot
    /// Note: the buffer capacity never shrinks so doing this does not free gpu memory.
    pub fn remove(&mut self, index: usize){
        self.data.remove(index);
        self.reset_after_index = index.min(self.reset_after_index);
    }

    pub fn modify<F>(&mut self, i: usize, action: F) where F: FnOnce(&mut E) {
        let x = &mut self.data[i];
        action(x);
        self.dirty.insert(i);
    }

    pub fn push(&mut self, x: E) {
        self.reset_after_index = self.data.len().min(self.reset_after_index);
        self.data.push(x);
    }

    fn update_buffer_slot(&self, i: usize) {
        let offset = (i * size_of::<Raw>()) as BufferAddress;
        debug_assert!(offset < self.buffer.size());
        self.ctx.queue.write_buffer(&self.buffer, offset, self.data[i].as_raw().as_buffer_bytes());
    }

    fn grow_buffer(&mut self, extra_slots: usize) {
        // seems dumb that im duplicating the data and writing it on the cpu instead of asking the gpu to copy from the old buffer
        let initial_contents = BufferVec::create_padded_raw_vec(&self.data, extra_slots);
        // but that does mean i dont need to worry about updates this frame
        self.dirty.clear();
        self.reset_after_index = self.data.len();
        let new_buffer = self.ctx.buffer_init("arraylist", &initial_contents, self.buffer.usage());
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

    pub(crate) fn buffer_array_push_remove_set(ctx: Rc<WindowContext>) {
        let mut list: BufferVec<Instance, InstanceRaw> = BufferVec::new(ctx, vec![], BufferUsages::COPY_SRC | BufferUsages::COPY_DST);

        assert_buffer_contents(&mut list);
        for i in 0..100 {
            let data = Instance {
                position: Vector4::new(-i as f32, i as f32, Instant::now().elapsed().as_secs_f32().round(), 1.0),
                ..Default::default()
            };
            list.push(data);
            assert_buffer_contents(&mut list);
        }

        for i in 0..10 {
            list.remove(i * 5);
            assert_buffer_contents(&mut list);
        }

        for i in 0..10 {
            let data = Instance {
                position: Vector4::new(i as f32, -(i as f32), Instant::now().elapsed().as_secs_f32().round(), 1.0),
                ..Default::default()
            };
            list.set(i * 5, data);
            assert_buffer_contents(&mut list);
        }
    }

    fn assert_buffer_contents<E: AsBufferSend<Raw>, Raw: BufferSendRaw>(list: &mut BufferVec<E, Raw>){
        // flush buffered changes
        let _ = list.update();

        // the test needs to read data back from the buffer
        assert!(list.buffer.usage().contains(BufferUsages::COPY_SRC));

        // make sure we didnt massively fuck up
        assert_eq!(list.buffer.size() as usize, list.buffer_capacity * size_of::<Raw>());
        assert!(list.buffer_capacity >= list.data.len());

        // create a mappable buffer big enough to hold all our data
        let empty = vec![Raw::default(); list.data.len()];
        let temp_readable = list.ctx.buffer_init("arraylist", &empty, BufferUsages::COPY_DST | BufferUsages::MAP_READ);
        let copy_size = (list.data.len() * size_of::<Raw>()) as BufferAddress;

        // copy our data into the new buffer
        let mut encoder = list.ctx.device.create_command_encoder(&CommandEncoderDescriptor { label: Some("test buffer array list")});
        encoder.copy_buffer_to_buffer(&list.buffer, 0, &temp_readable, 0, copy_size);
        list.ctx.queue.submit(std::iter::once(encoder.finish()));

        // wait until the new buffer is readable on the cpu
        let temp_view = temp_readable.slice(..);
        temp_view.map_async(MapMode::Read, |_| {});
        list.ctx.device.poll(wgpu::Maintain::Wait);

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
