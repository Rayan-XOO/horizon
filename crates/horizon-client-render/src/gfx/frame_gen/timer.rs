//! GPU time of frame generation's own passes, from timestamps between them, logged
//! every few seconds (`Horizon frame generation GPU: ...`). One frame in a few is
//! timed: a frame is timed only while the last one's readback is not in flight.
//! Needs timestamps inside encoders; without them it does nothing.

use std::sync::{
    Arc,
    atomic::{AtomicU8, Ordering},
};
use std::time::{Duration, Instant};

/// Timestamps a frame can write: one before the first pass, one after each.
const MAX: u32 = 64;
const IDLE: u8 = 0;
/// Written and resolved this frame; mapped once it is submitted (the next frame).
const RECORDED: u8 = 1;
const MAPPING: u8 = 2;
const MAPPED: u8 = 3;
const FAILED: u8 = 4;

pub struct StageTimer {
    queries: wgpu::QuerySet,
    resolve: wgpu::Buffer,
    read: wgpu::Buffer,
    state: Arc<AtomicU8>,
    period_ns: f32,
    /// This frame's stage names, after the first stamp, while it is timed.
    names: Vec<&'static str>,
    timing: bool,
    /// The last recorded frame's stage names.
    recorded: Vec<&'static str>,
    sums: Vec<(&'static str, f64)>,
    frames: u32,
    since: Instant,
}

impl StageTimer {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> Option<Self> {
        let need = wgpu::Features::TIMESTAMP_QUERY | wgpu::Features::TIMESTAMP_QUERY_INSIDE_ENCODERS;
        if !device.features().contains(need) {
            return None;
        }
        let size = u64::from(MAX) * 8;
        Some(Self {
            queries: device.create_query_set(&wgpu::QuerySetDescriptor {
                label: Some("Frame generation timestamps"),
                ty: wgpu::QueryType::Timestamp,
                count: MAX,
            }),
            resolve: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Frame generation timestamp resolve"),
                size,
                usage: wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            }),
            read: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Frame generation timestamp readback"),
                size,
                usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
            state: Arc::new(AtomicU8::new(IDLE)),
            period_ns: queue.get_timestamp_period(),
            names: Vec::new(),
            timing: false,
            recorded: Vec::new(),
            sums: Vec::new(),
            frames: 0,
            since: Instant::now(),
        })
    }

    /// The frame's first stamp: reads back an earlier frame's when it is ready, and
    /// times this one when nothing is in flight.
    pub fn begin(&mut self, encoder: &mut wgpu::CommandEncoder) {
        match self.state.load(Ordering::Acquire) {
            RECORDED => {
                self.state.store(MAPPING, Ordering::Release);
                let state = self.state.clone();
                self.read.slice(..).map_async(wgpu::MapMode::Read, move |r| {
                    state.store(if r.is_ok() { MAPPED } else { FAILED }, Ordering::Release);
                });
            }
            MAPPED => self.take(),
            _ => {}
        }
        self.timing = self.state.load(Ordering::Acquire) == IDLE;
        self.names.clear();
        if self.timing {
            encoder.write_timestamp(&self.queries, 0);
        }
    }

    /// A stamp after the stage `name`.
    pub fn stage(&mut self, encoder: &mut wgpu::CommandEncoder, name: &'static str) {
        if self.timing && (self.names.len() as u32) < MAX - 1 {
            self.names.push(name);
            encoder.write_timestamp(&self.queries, self.names.len() as u32);
        }
    }

    /// After the last stage: resolve this frame's stamps for reading back.
    pub fn end(&mut self, encoder: &mut wgpu::CommandEncoder) {
        if !self.timing || self.names.is_empty() {
            return;
        }
        let count = self.names.len() as u32 + 1;
        encoder.resolve_query_set(&self.queries, 0..count, &self.resolve, 0);
        encoder.copy_buffer_to_buffer(&self.resolve, 0, &self.read, 0, u64::from(count) * 8);
        self.recorded = std::mem::take(&mut self.names);
        self.state.store(RECORDED, Ordering::Release);
        self.timing = false;
    }

    fn take(&mut self) {
        {
            let Ok(data) = self.read.slice(..).get_mapped_range() else {
                self.state.store(FAILED, Ordering::Release);
                return;
            };
            let stamps: &[u64] = bytemuck::cast_slice(&data[..(self.recorded.len() + 1) * 8]);
            for (i, name) in self.recorded.iter().enumerate() {
                let ms = stamps[i + 1].wrapping_sub(stamps[i]) as f64 * f64::from(self.period_ns) / 1e6;
                match self.sums.iter_mut().find(|(n, _)| n == name) {
                    Some((_, sum)) => *sum += ms,
                    None => self.sums.push((name, ms)),
                }
            }
        }
        self.read.unmap();
        self.state.store(IDLE, Ordering::Release);
        self.frames += 1;
        if self.since.elapsed() >= Duration::from_secs(2) && self.frames > 0 {
            let n = f64::from(self.frames);
            let total: f64 = self.sums.iter().map(|(_, s)| s).sum::<f64>() / n;
            let parts: Vec<String> =
                self.sums.iter().map(|(name, s)| format!("{name} {:.2}", s / n)).collect();
            log::info!(
                "Horizon frame generation GPU: {:.2} ms a frame ({}), {} frames timed",
                total,
                parts.join(", "),
                self.frames
            );
            self.sums.clear();
            self.frames = 0;
            self.since = Instant::now();
        }
    }
}
