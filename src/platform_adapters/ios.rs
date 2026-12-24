// use eframe::{egui_wgpu::{self, winit}, wgpu};

// use crate::FrameboltApp;

// struct FrameboltIosAdapter {
//     window: Option<winit::window::Window>,

//     egui_ctx: egui::Context,
//     egui_state: Option<egui_winit::State>,

//     wgpu: Option<WgpuState>,

//     framebolt: FrameboltApp,
// }

// struct WgpuState {
//     instance: wgpu::Instance,
//     surface: wgpu::Surface<'static>,

//     adapter: wgpu::Adapter,
//     device: wgpu::Device,
//     queue: wgpu::Queue,

//     config: wgpu::SurfaceConfiguration,

//     egui_renderer: egui_wgpu::Renderer,
// }

// impl ApplicationHandler for FrameboltIosAdapter {
//     fn resumed(&mut self, event_loop: &ActiveEventLoop) {
//         let window = /* create window */;
        
//         let instance = wgpu::Instance::default();

//         let surface = instance
//             .create_surface(&window)
//             .unwrap();

//         // Request adapter
//         // Request device
//         // Determine surface format
//         // Configure surface
//         // Create egui renderer

//         let egui_ctx = egui::Context::default();

//         configure_egui(&egui_ctx);

//         let egui_state = egui_winit::State::new(
//             egui_ctx.clone(),
//             egui::ViewportId::ROOT,
//             &window,
//             None,
//             None,
//         );

//         self.wgpu = Some(WgpuState {
//             instance,
//             surface,
//             adapter,
//             device,
//             queue,
//             config,
//             egui_renderer,
//         });

//         self.window = Some(window);

//         self.egui_state
//     }

//     fn window_event(&mut self, event_loop: &ActiveEventLoop, window_id: WindowId, event: WindowEvent) {
//         // handle input, resize, redraw, etc
//     }
// }

// // let mut app = FrameboltApp::new();

// // loop {
// //     // winit gives you events/window state

// //     // egui-winit produces egui input

// //     let full_output = egui_ctx.run(raw_input, |ctx| {
// //         app.render(ctx, &mut render_context);
// //     });

// //     // egui-wgpu renders the egui output

// //     // wgpu presents the frame
// // }