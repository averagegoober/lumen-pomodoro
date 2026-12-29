#![windows_subsystem = "windows"]
mod lights;
#[cfg(feature = "gpu")]
mod render;
#[cfg(not(feature = "gpu"))]
#[path = "lite.rs"]
mod render;
mod storage;
mod timer;
mod ui;
mod windows;
use egui::ViewportId;
#[cfg(feature = "gpu")]
use futures_lite::future::block_on;
use std::{
    sync::Arc,
    time::{Duration, Instant},
};
use winit::{
    application::ApplicationHandler,
    dpi::LogicalSize,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, ControlFlow, EventLoop},
    platform::windows::WindowAttributesExtWindows,
    window::{Window, WindowId},
};
const ID: ViewportId = ViewportId::ROOT;
fn uptime() -> Duration {
    Duration::from_millis(unsafe {
        windows_sys::Win32::System::SystemInformation::GetTickCount64()
    })
}
struct App {
    sample: (Instant, Duration),
    desktop: windows::Desktop,
    next_save: Instant,
    calendar: Instant,
    win: Arc<Window>,
    #[cfg(feature = "gpu")]
    gpu: egui_wgpu::winit::Painter,
    input: egui_winit::State,
    panel: ui::Panel,
    glass: render::Glass,
    hidden: bool,
    wake: Option<Instant>,
}
#[derive(Default)]
struct Root(Option<App>);
impl ApplicationHandler for Root {
    fn resumed(&mut self, el: &ActiveEventLoop) {
        if self.0.is_some() {
            return;
        }
        let panel = storage::load();
        let size = if panel.data.compact {
            LogicalSize::new(272., 344.)
        } else {
            LogicalSize::new(400., 560.)
        };
        let win = Arc::new(
            el.create_window(
                Window::default_attributes()
                    .with_title("Lumen")
                    .with_decorations(false)
                    .with_transparent(cfg!(feature = "gpu"))
                    .with_no_redirection_bitmap(cfg!(feature = "gpu"))
                    .with_resizable(false)
                    .with_inner_size(size),
            )
            .unwrap(),
        );
        if panel.data.pin {
            win.set_window_level(winit::window::WindowLevel::AlwaysOnTop)
        }
        let desktop = windows::Desktop::new(&win);
        desktop.resize(&win);
        let ctx = egui::Context::default();
        let mut fonts = egui::FontDefinitions::default();
        let path = std::path::PathBuf::from(
            std::env::var_os("WINDIR").unwrap_or_else(|| r"C:\Windows".into()),
        )
        .join("Fonts/segoeui.ttf");
        if let Ok(bytes) =
            std::fs::read(&path).or_else(|_| std::fs::read(path.with_file_name("arial.ttf")))
        {
            fonts
                .font_data
                .insert("Segoe".into(), Arc::new(egui::FontData::from_owned(bytes)));
            for family in fonts.families.values_mut() {
                family.insert(0, "Segoe".into())
            }
            ctx.set_fonts(fonts);
        }
        ctx.options_mut(|opts| opts.zoom_with_keyboard = false);
        #[cfg(feature = "gpu")]
        let gpu = {
            let mut config = egui_wgpu::WgpuConfiguration::default();
            if let egui_wgpu::WgpuSetup::CreateNew(s) = &mut config.wgpu_setup {
                s.instance_descriptor
                    .backend_options
                    .dx12
                    .presentation_system = wgpu::Dx12SwapchainKind::DxgiFromVisual;
                s.instance_descriptor.flags = wgpu::InstanceFlags::empty();
                s.device_descriptor = Arc::new(|_| wgpu::DeviceDescriptor {
                    required_limits: wgpu::Limits {
                        max_non_sampler_bindings: 1024,
                        ..Default::default()
                    },
                    memory_hints: wgpu::MemoryHints::Manual {
                        suballocated_device_memory_block_size: 4194304..8388608,
                    },
                    ..Default::default()
                });
                s.power_preference = wgpu::PowerPreference::HighPerformance;
            }
            let mut gpu = block_on(egui_wgpu::winit::Painter::new(
                ctx.clone(),
                config,
                true,
                Default::default(),
            ));
            block_on(gpu.set_window(ID, Some(win.clone()))).unwrap();
            eprintln!("{:?}", gpu.render_state().unwrap().adapter.get_info());
            gpu
        };
        let input = egui_winit::State::new(
            ctx,
            ID,
            el,
            Some(win.scale_factor() as f32),
            None,
            Some(if cfg!(feature = "gpu") { 2048 } else { 1024 }),
        );
        win.request_redraw();
        self.0 = Some(App {
            sample: (Instant::now(), uptime()),
            desktop,
            next_save: Instant::now() + Duration::from_secs(15),
            calendar: Instant::now(),
            panel,
            #[cfg(not(feature = "gpu"))]
            glass: render::Glass::new(&win),
            #[cfg(feature = "gpu")]
            glass: render::Glass::new(gpu.render_state().unwrap()),
            win,
            #[cfg(feature = "gpu")]
            gpu,
            input,
            hidden: false,
            wake: None,
        });
    }
    fn window_event(&mut self, el: &ActiveEventLoop, _: WindowId, e: WindowEvent) {
        let Some(a) = &mut self.0 else { return };
        let w = &a.win.clone();
        a.update(Instant::now());
        let response = a.input.on_window_event(w, &e);
        match e {
            WindowEvent::CloseRequested => el.exit(),
            WindowEvent::Occluded(v) => {
                a.hidden = v;
                #[cfg(not(feature = "gpu"))]
                if v {
                    a.glass.release_buffers();
                }
                if !v {
                    w.request_redraw()
                }
            }
            WindowEvent::Resized(size) => {
                if size.width > 0 && size.height > 0 {
                    a.desktop.resize(w);
                    #[cfg(feature = "gpu")]
                    a.gpu.on_window_resized(
                        ID,
                        size.width.try_into().unwrap(),
                        size.height.try_into().unwrap(),
                    );
                    w.request_redraw()
                }
            }
            WindowEvent::RedrawRequested => {
                if a.hidden || w.is_minimized() == Some(true) || w.is_visible() == Some(false) {
                    a.wake = None;
                    return;
                }
                let ctx = a.input.egui_ctx().clone();
                let before = a.panel.data.clone();
                let old = (
                    a.panel.timer.mode,
                    a.panel.timer.running(),
                    a.panel.timer.elapsed,
                );
                #[allow(unused_mut)]
                let mut out = ctx.run_ui(a.input.take_egui_input(w), |ui| {
                    a.panel.show(ui, w, &a.glass);
                });
                a.input.handle_platform_output(w, out.platform_output);
                let shapes = ctx.tessellate(out.shapes, out.pixels_per_point);
                #[cfg(not(feature = "gpu"))]
                a.glass
                    .present(w, out.pixels_per_point, &shapes, &out.textures_delta);
                #[cfg(feature = "gpu")]
                {
                    let capture = vec![];
                    #[cfg(feature = "png")]
                    let name = if a.panel.settings {
                        "target/settings.png"
                    } else if a.panel.data.compact {
                        "target/compact.png"
                    } else {
                        "target/preview.png"
                    };
                    #[cfg(feature = "png")]
                    let capture = if ctx.cumulative_frame_nr() == 2
                        || (a.panel.data.compact || a.panel.settings)
                            && out.viewport_output[&ID].repaint_delay == Duration::MAX
                    {
                        vec![egui::ScreenshotCallback::new(move |im| {
                            let mut enc = png::Encoder::new(
                                std::fs::File::create(name).unwrap(),
                                im.width() as u32,
                                im.height() as u32,
                            );
                            enc.set_color(png::ColorType::Rgba);
                            enc.write_header()
                                .unwrap()
                                .write_image_data(
                                    &im.pixels()
                                        .iter()
                                        .flat_map(|c| c.to_srgba_unmultiplied())
                                        .collect::<Vec<_>>(),
                                )
                                .unwrap();
                        })]
                    } else {
                        capture
                    };
                    a.gpu.paint_and_update_textures(
                        ID,
                        out.pixels_per_point,
                        [0.; 4],
                        &shapes,
                        &mut out.textures_delta,
                        capture,
                        w,
                    );
                }
                if before != a.panel.data
                    || old
                        != (
                            a.panel.timer.mode,
                            a.panel.timer.running(),
                            a.panel.timer.elapsed,
                        )
                {
                    a.save();
                }
                if a.panel.hide {
                    a.panel.hide = false;
                    #[cfg(not(feature = "gpu"))]
                    a.glass.release_buffers();
                    if a.desktop.registered {
                        a.desktop.hide()
                    } else {
                        a.win.set_minimized(true)
                    }
                }
                if a.panel.exit {
                    el.exit()
                }
                let delay = out.viewport_output[&ID].repaint_delay;
                #[cfg(debug_assertions)]
                eprintln!("frame {delay:?}");
                a.wake = if delay == Duration::MAX {
                    None
                } else {
                    Instant::now().checked_add(delay)
                };
            }
            _ => {
                if response.repaint {
                    w.request_redraw()
                }
            }
        }
    }
    fn about_to_wait(&mut self, el: &ActiveEventLoop) {
        let Some(a) = &mut self.0 else { return };
        if a.wake.is_some_and(|t| t <= Instant::now()) {
            a.wake = None;
            a.win.request_redraw()
        }
        let now = Instant::now();
        a.update(now);
        let mut wake = a.calendar.min(a.wake.unwrap_or(a.calendar));
        if a.panel.timer.running() {
            let delay = if a.hidden
                || !a.win.is_visible().unwrap_or(true)
                || a.win.is_minimized() == Some(true)
            {
                a.panel
                    .length()
                    .saturating_sub(a.panel.timer.elapsed)
                    .min(Duration::from_secs(15))
            } else {
                Duration::from_nanos(1_000_000_000 - a.panel.timer.elapsed.subsec_nanos() as u64)
            };
            wake = wake.min(now + delay);
        }
        el.set_control_flow(ControlFlow::WaitUntil(wake))
    }
}
impl App {
    fn save(&mut self) {
        self.panel.save_failed = storage::save(&mut self.panel).is_err();
        self.next_save = Instant::now() + Duration::from_secs(15);
    }
    fn update(&mut self, now: Instant) {
        let up = uptime();
        self.panel
            .timer
            .account_suspend(now - self.sample.0, up.saturating_sub(self.sample.1));
        self.sample = (now, up);
        let timer = &self.panel.timer;
        let focus = timer.mode == timer::Mode::Focus;
        let interval = timer.interval(now);
        let left = self.panel.length().saturating_sub(timer.elapsed);
        let previous = timer.elapsed.as_secs();
        let done = self.panel.tick(now);
        let calendar = now >= self.calendar;
        if calendar || done {
            let credit = if focus {
                left.min(interval)
            } else {
                Duration::ZERO
            };
            self.calendar =
                now + storage::rollover(&mut self.panel, credit, interval.saturating_sub(left));
        }
        if done {
            self.desktop.notify(focus)
        }
        if done || (self.panel.timer.running() && now >= self.next_save) {
            self.save()
        }
        if (calendar || done || previous != self.panel.timer.elapsed.as_secs())
            && !self.hidden
            && self.win.is_minimized() != Some(true)
            && self.win.is_visible() != Some(false)
        {
            self.win.request_redraw()
        }
    }
}
impl Drop for App {
    fn drop(&mut self) {
        self.save();
    }
}
fn main() {
    EventLoop::new()
        .unwrap()
        .run_app(&mut Root::default())
        .unwrap()
}
