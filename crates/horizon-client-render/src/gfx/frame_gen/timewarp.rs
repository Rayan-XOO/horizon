//! Rotation-only async timewarp: one fullscreen pass that reprojects the
//! previous world colour by the camera's rotation (no optical flow, no
//! motion vectors, no depth).
use glam::{Mat3, Mat4};

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct Params {
    warp: [[f32; 4]; 4],
}

pub struct Timewarp {
    pipeline: wgpu::RenderPipeline,
    layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    params: wgpu::Buffer,
}

impl Timewarp {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Timewarp"),
            source: wgpu::ShaderSource::Wgsl(include_str!("timewarp.wgsl").into()),
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("Timewarp"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("Timewarp"),
            bind_group_layouts: &[Some(&layout)],
            ..Default::default()
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("Timewarp"),
            layout: Some(&pipeline_layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        let params = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Timewarp params"),
            size: std::mem::size_of::<Params>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("Timewarp"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            address_mode_w: wgpu::AddressMode::ClampToEdge,
            ..Default::default()
        });
        Self {
            pipeline,
            layout,
            sampler,
            params,
        }
    }

    pub fn dispatch(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        previous: &wgpu::TextureView,
        target: &wgpu::TextureView,
        warp: Mat4,
    ) {
        queue.write_buffer(
            &self.params,
            0,
            bytemuck::bytes_of(&Params {
                warp: warp.to_cols_array_2d(),
            }),
        );
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("Timewarp"),
            layout: &self.layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.params.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(previous),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&self.sampler),
                },
            ],
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Timewarp"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.draw(0..3, 0..1);
    }
}

/// Maps the current clip-space position (a point on the projection plane) into
/// the previous frame's clip space using only the cameras' rotations.
///
/// The projection matches `world_projection`: reversed-Z (`far`, then `near`).
pub fn rotation_only_warp(
    previous_view_proj: Mat4,
    current_view_proj: Mat4,
    fov_y: f32,
    aspect: f32,
    near: f32,
    far: f32,
) -> Mat4 {
    let proj = Mat4::perspective_rh(fov_y, aspect, far, near);
    let inv_proj = proj.inverse();
    let view_prev = inv_proj * previous_view_proj;
    let view_curr = inv_proj * current_view_proj;
    let r_prev = Mat3::from_cols(
        view_prev.x_axis.truncate(),
        view_prev.y_axis.truncate(),
        view_prev.z_axis.truncate(),
    );
    let r_curr = Mat3::from_cols(
        view_curr.x_axis.truncate(),
        view_curr.y_axis.truncate(),
        view_curr.z_axis.truncate(),
    );
    let inv_r = r_curr.inverse();
    proj * Mat4::from_mat3(r_prev * inv_r) * inv_proj
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_still_camera_is_the_identity_warp() {
        let proj = Mat4::perspective_rh(1.0, 16.0 / 9.0, 1000.0, 0.05);
        let view = Mat4::look_to_rh(glam::Vec3::ZERO, glam::Vec3::Z, glam::Vec3::Y);
        let vp = proj * view;
        let w = rotation_only_warp(vp, vp, 1.0, 16.0 / 9.0, 0.05, 1000.0);
        let p = w * glam::Vec4::new(0.2, -0.3, 1.0, 1.0);
        let ndc = p.truncate() / p.w;
        assert!((ndc.x - 0.2).abs() < 1e-4 && (ndc.y + 0.3).abs() < 1e-4, "{ndc}");
    }
}
