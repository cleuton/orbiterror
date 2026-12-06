//! Connection to the graphics card, with or without a window.

use std::fmt;

#[derive(Debug)]
pub enum GpuError {
    Surface(String),
    Adapter(String),
    Device(String),
    NoSurface,
    ReadBack(String),
}

impl fmt::Display for GpuError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Surface(why) => write!(f, "cannot draw into the window: {why}"),
            Self::Adapter(why) => write!(f, "no usable graphics adapter: {why}"),
            Self::Device(why) => write!(f, "cannot open the graphics device: {why}"),
            Self::NoSurface => write!(f, "there is no window surface to draw into"),
            Self::ReadBack(why) => write!(f, "cannot read an image back: {why}"),
        }
    }
}

impl std::error::Error for GpuError {}

struct Window {
    surface: wgpu::Surface<'static>,
    config: wgpu::SurfaceConfiguration,
}

pub struct Gpu {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    window: Option<Window>,
}

impl Gpu {
    /// A device with no window, for tests.
    pub fn headless() -> Result<Self, GpuError> {
        let instance = wgpu::Instance::default();
        let (_, device, queue) = pollster::block_on(connect(&instance, None))?;
        Ok(Self {
            device,
            queue,
            window: None,
        })
    }

    // snippet: surface
    /// A device that draws into a window of the given size in pixels.
    pub fn for_surface(
        target: impl Into<wgpu::SurfaceTarget<'static>>,
        width: u32,
        height: u32,
    ) -> Result<Self, GpuError> {
        let instance = wgpu::Instance::default();
        let surface = instance
            .create_surface(target)
            .map_err(|e| GpuError::Surface(e.to_string()))?;
        let (adapter, device, queue) = pollster::block_on(connect(&instance, Some(&surface)))?;
        let mut config = surface
            .get_default_config(&adapter, width.max(1), height.max(1))
            .ok_or_else(|| GpuError::Surface("the adapter cannot present to it".into()))?;
        // Our colours are already encoded for the screen, so a format that
        // stores them unchanged is preferred.
        let formats = surface.get_capabilities(&adapter).formats;
        if let Some(format) = formats.into_iter().find(|f| !f.is_srgb()) {
            config.format = format;
        }
        config.present_mode = wgpu::PresentMode::AutoVsync;
        surface.configure(&device, &config);
        Ok(Self {
            device,
            queue,
            window: Some(Window { surface, config }),
        })
    }
    // end snippet: surface

    pub fn surface_format(&self) -> Option<wgpu::TextureFormat> {
        self.window.as_ref().map(|w| w.config.format)
    }

    pub fn surface_size(&self) -> (u32, u32) {
        self.window
            .as_ref()
            .map_or((0, 0), |w| (w.config.width, w.config.height))
    }

    /// Adopts a new window size. A zero size (minimised window) is ignored.
    pub fn resize(&mut self, width: u32, height: u32) {
        if let Some(window) = &mut self.window {
            if width > 0 && height > 0 {
                window.config.width = width;
                window.config.height = height;
                window.surface.configure(&self.device, &window.config);
            }
        }
    }

    // snippet: acquire
    /// The next window image, or `None` if this frame has to be skipped.
    pub fn acquire(&mut self) -> Option<wgpu::SurfaceTexture> {
        use wgpu::CurrentSurfaceTexture as Current;

        let window = self.window.as_mut()?;
        match window.surface.get_current_texture() {
            Current::Success(frame) | Current::Suboptimal(frame) => Some(frame),
            Current::Outdated | Current::Lost => {
                // Configuring again repairs the surface for the next frame.
                window.surface.configure(&self.device, &window.config);
                None
            }
            other => {
                log::debug!("frame skipped: {other:?}");
                None
            }
        }
    }
    // end snippet: acquire

    /// Copies an RGBA8 texture into ordinary memory, four bytes per pixel.
    pub fn read_rgba(&self, texture: &wgpu::Texture) -> Result<Vec<u8>, GpuError> {
        let size = texture.size();
        let row = size.width * 4;
        // Rows in a copy buffer must start on a fixed boundary.
        let padded = row.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("read back"),
            size: u64::from(padded) * u64::from(size.height),
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded),
                    rows_per_image: None,
                },
            },
            size,
        );
        self.queue.submit([encoder.finish()]);

        let slice = buffer.slice(..);
        slice.map_async(wgpu::MapMode::Read, |result| {
            if let Err(error) = result {
                log::error!("mapping failed: {error}");
            }
        });
        self.device
            .poll(wgpu::PollType::wait_indefinitely())
            .map_err(|e| GpuError::ReadBack(e.to_string()))?;
        let data = slice
            .get_mapped_range()
            .map_err(|e| GpuError::ReadBack(e.to_string()))?;
        Ok(data
            .chunks(padded as usize)
            .flat_map(|line| &line[..row as usize])
            .copied()
            .collect())
    }
}

// snippet: connect
async fn connect(
    instance: &wgpu::Instance,
    surface: Option<&wgpu::Surface<'static>>,
) -> Result<(wgpu::Adapter, wgpu::Device, wgpu::Queue), GpuError> {
    let adapter = instance
        .request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::HighPerformance,
            compatible_surface: surface,
            ..Default::default()
        })
        .await
        .map_err(|e| GpuError::Adapter(e.to_string()))?;
    log::info!("graphics adapter: {}", adapter.get_info().name);
    let (device, queue) = adapter
        .request_device(&wgpu::DeviceDescriptor::default())
        .await
        .map_err(|e| GpuError::Device(e.to_string()))?;
    Ok((adapter, device, queue))
}
// end snippet: connect
