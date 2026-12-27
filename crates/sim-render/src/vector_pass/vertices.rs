use std::future::Future;
use std::pin::Pin;
use std::sync::{Mutex, PoisonError};
use std::task::{Context, Poll, Waker};

use super::{MIN_VERTEX_CAPACITY, VectorVertex, too_large};
use crate::RenderError;

/// What the device says about an allocation, once it says it.
#[cfg(not(target_arch = "wasm32"))]
pub(super) type Report = Pin<Box<dyn Future<Output = Option<wgpu::Error>> + Send>>;
/// What the device says about an allocation, once it says it.
#[cfg(target_arch = "wasm32")]
pub(super) type Report = Pin<Box<dyn Future<Output = Option<wgpu::Error>>>>;

struct Allocation {
    buffer: wgpu::Buffer,
    capacity_bytes: u64,
    /// Present until the device has answered whether it had the memory.
    unanswered: Option<Mutex<Report>>,
}

/// A growing vertex buffer that forgets an allocation the device had no memory for.
///
/// wgpu hands out a buffer object even when the allocation failed. Keeping one would make
/// every scene that fits its nominal capacity fail as well.
pub(super) struct VertexStore {
    label: &'static str,
    allocation: Option<Allocation>,
}

impl VertexStore {
    pub(super) const fn new(label: &'static str) -> Self {
        Self {
            label,
            allocation: None,
        }
    }

    pub(super) fn buffer(&self) -> Option<&wgpu::Buffer> {
        self.allocation.as_ref().map(|a| &a.buffer)
    }

    /// Writes `vertices` to the start of the buffer, allocating a larger one when needed.
    pub(super) fn upload(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        vertices: &[VectorVertex],
    ) -> Result<(), RenderError> {
        let bytes: &[u8] = bytemuck::cast_slice(vertices);
        let needed = bytes.len() as u64;
        // An allocation that turns out to have failed since the last upload is replaced below.
        self.settle().ok();
        if self
            .allocation
            .as_ref()
            .is_none_or(|a| needed > a.capacity_bytes)
        {
            let capacity = capacity_for(needed, device.limits().max_buffer_size)
                .ok_or_else(|| too_large(device, vertices.len()))?;
            self.allocate(device, capacity)?;
        }
        if let Some(buffer) = self.buffer() {
            queue.write_buffer(buffer, 0, bytes);
        }
        Ok(())
    }

    fn allocate(&mut self, device: &wgpu::Device, capacity: u64) -> Result<(), RenderError> {
        self.allocation = None;
        let scope = device.push_error_scope(wgpu::ErrorFilter::OutOfMemory);
        let buffer = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some(self.label),
            size: capacity,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        self.adopt(buffer, capacity, Box::pin(scope.pop()))
    }

    /// Takes `buffer` into use unless `report` already says that its allocation failed.
    pub(super) fn adopt(
        &mut self,
        buffer: wgpu::Buffer,
        capacity_bytes: u64,
        report: Report,
    ) -> Result<(), RenderError> {
        self.allocation = Some(Allocation {
            buffer,
            capacity_bytes,
            unanswered: Some(Mutex::new(report)),
        });
        self.settle()
    }

    /// Looks, without waiting, whether the device has answered; native backends answer at
    /// once, browsers later. Forgets the allocation if it failed.
    fn settle(&mut self) -> Result<(), RenderError> {
        let Some(allocation) = &mut self.allocation else {
            return Ok(());
        };
        let Some(report) = &mut allocation.unanswered else {
            return Ok(());
        };
        let report = report.get_mut().unwrap_or_else(PoisonError::into_inner);
        let answer = report
            .as_mut()
            .poll(&mut Context::from_waker(Waker::noop()));
        match answer {
            Poll::Pending => Ok(()),
            Poll::Ready(None) => {
                allocation.unanswered = None;
                Ok(())
            }
            Poll::Ready(Some(source)) => {
                let bytes = allocation.capacity_bytes;
                self.allocation = None;
                Err(RenderError::OutOfMemory {
                    what: self.label,
                    bytes,
                    source,
                })
            }
        }
    }
}

/// Bytes to allocate for `needed`, or `None` when it exceeds `max`.
fn capacity_for(needed: u64, max: u64) -> Option<u64> {
    let stride = std::mem::size_of::<VectorVertex>() as u64;
    let capacity = needed
        .max(MIN_VERTEX_CAPACITY * stride)
        .checked_next_power_of_two()
        .unwrap_or(needed)
        .min(max);
    (needed <= capacity).then_some(capacity)
}
