use egui_wgpu::{Callback, CallbackResources, CallbackTrait, RenderState};
use wgpu::{util::DeviceExt, *};
#[derive(Clone)]
pub struct Glass {
    pipeline: RenderPipeline,
    group: BindGroup,
    params: Buffer,
    queue: Queue,
}
impl Glass {
    pub fn new(state: RenderState) -> Self {
        let device = &state.device;
        let module = device.create_shader_module(include_wgsl!("glass.wgsl"));
        let pipeline = device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("Glass"),
            layout: None,
            vertex: VertexState {
                module: &module,
                entry_point: Some("vs"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(FragmentState {
                module: &module,
                entry_point: Some("fs"),
                targets: &[Some(state.target_format.into())],
                compilation_options: Default::default(),
            }),
            primitive: Default::default(),
            multisample: Default::default(),
            depth_stencil: None,
            multiview_mask: None,
            cache: None,
        });
        let pixels = crate::lights::blurred();
        let tex = device.create_texture_with_data(
            &state.queue,
            &TextureDescriptor {
                label: Some("Blur cache"),
                size: Extent3d {
                    width: 80,
                    height: 112,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: TextureDimension::D2,
                format: TextureFormat::Rgba8Unorm,
                usage: TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            },
            Default::default(),
            bytemuck::cast_slice(&pixels),
        );
        let sampler = device.create_sampler(&SamplerDescriptor {
            mag_filter: FilterMode::Linear,
            ..Default::default()
        });
        let params = device.create_buffer(&BufferDescriptor {
            label: None,
            size: 32,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let group = device.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &[
                BindGroupEntry {
                    binding: 0,
                    resource: BindingResource::TextureView(&tex.create_view(&Default::default())),
                },
                BindGroupEntry {
                    binding: 1,
                    resource: BindingResource::Sampler(&sampler),
                },
                BindGroupEntry {
                    binding: 2,
                    resource: params.as_entire_binding(),
                },
            ],
        });
        Self {
            pipeline,
            group,
            params,
            queue: state.queue,
        }
    }
    pub fn draw(&self, ui: &egui::Ui, phase: f32, rgb: [u8; 3]) {
        let r = ui.max_rect();
        self.queue.write_buffer(
            &self.params,
            0,
            bytemuck::cast_slice(&[
                r.width(),
                r.height(),
                phase,
                0.,
                rgb[0] as f32 / 255.,
                rgb[1] as f32 / 255.,
                rgb[2] as f32 / 255.,
                0.,
            ]),
        );
        ui.painter()
            .add(Callback::new_paint_callback(r, self.clone()));
    }
}
impl CallbackTrait for Glass {
    fn paint(
        &self,
        _: egui::PaintCallbackInfo,
        pass: &mut RenderPass<'static>,
        _: &CallbackResources,
    ) {
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.group, &[]);
        pass.draw(0..3, 0..1);
    }
}
