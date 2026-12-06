//! The ray tracing pass: one ray per pixel through the maze grid.

use bytemuck::{Pod, Zeroable};
use game_core::effects::{MAX_PARTICLES, MAX_SCORCHES, SCORCH_RADIUS};
use game_core::gun::FLASH_TICKS;
use game_core::{Game, LightKind, Maze, Vec3, MAX_LIGHTS};

use crate::creatures::CreatureData;
use crate::gpu::Gpu;

pub const OUTPUT_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// Tangent of half the horizontal field of view (90 degrees).
const TAN_HALF_FOV: f32 = 1.0;
/// Half width of the lantern beam: where the light ends and where it is full.
const OUTER_DEGREES: f32 = 17.5;
const INNER_DEGREES: f32 = 12.0;
const LANTERN_POWER: f32 = 9.0;
/// Colour and strength of the red lamp at the shuttle bay door.
const EXIT_LIGHT: [f32; 3] = [1.4, 0.06, 0.03];
const SPARK_LIGHT: [f32; 3] = [0.55, 0.72, 1.0];
/// Spark light is a little stronger than its colour; the bulb seen directly
/// is stronger still.
const SPARK_POWER: f32 = 1.3;
const SPARK_SHINE: f32 = 6.0 / SPARK_POWER;
const EXIT_SHINE: f32 = 2.0;
const LAMP_LIGHT: [f32; 3] = [1.0, 0.84, 0.58];
const LAMP_POWER: f32 = 1.4;
/// The light of a shot, of the spot it strikes and of a refill.
const FLASH_LIGHT: [f32; 3] = [1.0, 0.45, 0.28];
const FLASH_POWER: f32 = 2.2;
const IMPACT_LIGHT: [f32; 3] = [1.0, 0.55, 0.22];
const IMPACT_POWER: f32 = 1.2;
const REFILL_LIGHT: [f32; 3] = [0.10, 0.95, 0.80];
const REFILL_POWER: f32 = 0.22;
/// The lights of the living and the thrown things.
const STICK_LIGHT: [f32; 3] = [0.55, 0.95, 1.0];
const STICK_LIGHT_POWER: f32 = 0.7;
const TELEGRAPH_LIGHT: [f32; 3] = [0.6, 1.0, 0.2];
const TELEGRAPH_POWER: f32 = 0.9;
const BOLT_LIGHT: [f32; 3] = [0.75, 1.0, 0.45];
const BOLT_POWER: f32 = 1.6;
const BURST_LIGHT: [f32; 3] = [1.0, 0.55, 0.2];
const BURST_POWER: f32 = 3.0;
const BURST_SHINE: f32 = 4.0 / BURST_POWER;
/// A spark is drawn as a streak this many seconds long.
const STREAK_SECONDS: f32 = 0.022;
/// How thick the dust is, and how far a ray is followed through it.
const DUST_STRENGTH: f32 = 0.03;
const DUST_RANGE: f32 = 12.0;
const SHADER: &str = concat!(
    include_str!("../shaders/trace.wgsl"),
    include_str!("../shaders/viewmodel.wgsl"),
    include_str!("../shaders/creatures.wgsl")
);

/// Choices about one frame that are not part of the game itself.
#[derive(Clone, Copy, Debug)]
pub struct View {
    /// How far to draw between the last two simulation ticks, 0 to 1.
    pub alpha: f32,
    /// Dust in the lantern beam (the F4 key switches it).
    pub dust: bool,
}

// snippet: uniform-struct
/// One entry of the light list; matches `Light` in `trace.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
pub struct LightUniform {
    /// Position, and the kind of light in the last number.
    position: [f32; 4],
    /// Colour already multiplied by brightness, and how strongly the bulb shines.
    colour: [f32; 4],
}

/// Matches `Frame` in `trace.wgsl`. Every field is four numbers wide, so the
/// Rust and shader layouts agree without padding: 46 fields of 16 bytes.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct FrameUniforms {
    camera_position: [f32; 4],
    camera_forward: [f32; 4],
    camera_right: [f32; 4],
    camera_up: [f32; 4],
    lantern_position: [f32; 4],
    lantern_direction: [f32; 4],
    lantern_cone: [f32; 4],
    lights: [LightUniform; MAX_LIGHTS],
    /// On or off, strength, longest ray, unused.
    dust: [f32; 4],
    /// Seconds since the station broke up (negative: it has not), unused.
    effects: [f32; 4],
    /// How far the hand is moved from rest, and its nose up angle.
    gun_pose: [f32; 4],
    /// Charged (0 or 1), flash strength, beam showing, unused.
    gun_flags: [f32; 4],
    beam_start: [f32; 4],
    beam_end: [f32; 4],
    /// Maze size, image width, image height, number of lights used.
    sizes: [u32; 4],
}
// end snippet: uniform-struct

// snippet: effects-upload
/// One burn mark; matches `Scorch` in `trace.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
struct ScorchData {
    /// Where, and its age in ticks.
    point: [f32; 4],
    /// Which way its face looks, and its radius.
    normal: [f32; 4],
}

#[repr(C)]
#[derive(Clone, Copy, Debug, Default, Pod, Zeroable)]
struct ParticleData {
    /// Where, and how bright.
    head: [f32; 4],
    tail: [f32; 4],
}

/// Matches `Effects` in `trace.wgsl`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable)]
pub struct EffectsData {
    counts: [u32; 4],
    low: [f32; 4],
    high: [f32; 4],
    scorches: [ScorchData; MAX_SCORCHES],
    particles: [ParticleData; MAX_PARTICLES],
}

impl EffectsData {
    /// The burn marks and sparks of a game, drawn `alpha` of the way between
    /// the last two ticks.
    pub fn new(game: &Game, alpha: f32) -> Box<Self> {
        let mut data = Box::new(Self::zeroed());
        let four = |v: Vec3, w: f32| [v.x, v.y, v.z, w];
        let effects = &game.arms().effects;
        let now = game.animation_tick();
        for (slot, mark) in data.scorches.iter_mut().zip(effects.scorches()) {
            slot.point = four(mark.point, now.saturating_sub(mark.born) as f32);
            slot.normal = four(mark.normal, SCORCH_RADIUS);
        }
        let (mut low, mut high) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
        for (slot, spark) in data.particles.iter_mut().zip(effects.particles()) {
            let head = spark.previous.lerp(spark.position, alpha);
            let tail = head - spark.velocity * STREAK_SECONDS;
            slot.head = four(head, 1.0 - spark.age as f32 / spark.life as f32);
            slot.tail = four(tail, f32::from(u8::from(spark.goo)));
            low = low.min(head).min(tail);
            high = high.max(head).max(tail);
        }
        let sparks = effects.particles().len();
        if sparks > 0 {
            // A margin for the width of the streaks, even seen from afar.
            data.low = four(low - Vec3::splat(0.2), 0.0);
            data.high = four(high + Vec3::splat(0.2), 0.0);
        }
        data.counts = [effects.scorches().len() as u32, sparks as u32, 0, 0];
        data
    }
}
// end snippet: effects-upload

impl FrameUniforms {
    // snippet: uniform-fill
    pub fn new(game: &Game, view: &View, width: u32, height: u32) -> Self {
        let position = game.interpolated_position(view.alpha);
        // The same camera that a shot flies along.
        let camera = game.camera(position);
        let lantern = game.player.lantern(position);
        let aspect = height as f32 / width as f32;
        let four = |v: Vec3, w: f32| [v.x, v.y, v.z, w];
        let effects = game.destroyed_seconds().unwrap_or(-1.0);

        // Unused places keep a colour of zero, which the shader never reads:
        // it only goes as far as the number of lights.
        let mut lights = [LightUniform::default(); MAX_LIGHTS];
        let list = game.lights();
        for (slot, light) in lights.iter_mut().zip(&list) {
            let (colour, power, shine, kind) = match light.kind {
                LightKind::Exit => (EXIT_LIGHT, 1.0, EXIT_SHINE, 0.0),
                LightKind::Spark => (SPARK_LIGHT, SPARK_POWER, SPARK_SHINE, 1.0),
                LightKind::Lamp => (LAMP_LIGHT, LAMP_POWER, 0.0, 2.0),
                LightKind::Flash => (FLASH_LIGHT, FLASH_POWER, 0.0, 3.0),
                LightKind::Impact => (IMPACT_LIGHT, IMPACT_POWER, 0.0, 4.0),
                LightKind::Refill => (REFILL_LIGHT, REFILL_POWER, 0.0, 5.0),
                LightKind::GlowStick => (STICK_LIGHT, STICK_LIGHT_POWER, 0.0, 6.0),
                LightKind::Telegraph => (TELEGRAPH_LIGHT, TELEGRAPH_POWER, 0.0, 7.0),
                LightKind::Bolt => (BOLT_LIGHT, BOLT_POWER, 0.0, 8.0),
                LightKind::Explosion => (BURST_LIGHT, BURST_POWER, BURST_SHINE, 9.0),
            };
            let amount = light.intensity * power;
            slot.position = four(light.position, kind);
            slot.colour = [
                colour[0] * amount,
                colour[1] * amount,
                colour[2] * amount,
                shine * light.intensity,
            ];
        }

        let pose = game.pose();
        let gun = &game.arms().gun;
        let flash = gun
            .since_shot()
            .filter(|&ticks| ticks < FLASH_TICKS)
            .map_or(0.0, |ticks| 1.0 - ticks as f32 / FLASH_TICKS as f32);
        let beam = game.beam(position);
        let (beam_start, beam_end) = beam.unwrap_or_default();

        Self {
            camera_position: four(camera.eye, TAN_HALF_FOV),
            camera_forward: four(camera.forward, game.elapsed_seconds() as f32),
            camera_right: four(camera.right, TAN_HALF_FOV * aspect),
            camera_up: four(camera.up, 0.0),
            lantern_position: four(
                lantern.position,
                f32::from(u8::from(game.player.lantern_on)),
            ),
            lantern_direction: four(lantern.direction, 0.0),
            lantern_cone: [
                OUTER_DEGREES.to_radians().cos(),
                INNER_DEGREES.to_radians().cos(),
                LANTERN_POWER,
                0.0,
            ],
            lights,
            dust: [
                f32::from(u8::from(view.dust)),
                DUST_STRENGTH,
                DUST_RANGE,
                0.0,
            ],
            effects: [effects, 0.0, 0.0, 0.0],
            gun_pose: four(pose.offset, pose.pitch),
            gun_flags: [
                f32::from(u8::from(gun.charges() > 0)),
                flash,
                f32::from(u8::from(beam.is_some())),
                0.0,
            ],
            beam_start: four(beam_start, 0.0),
            beam_end: four(beam_end, 0.0),
            sizes: [game.maze.size().tiles(), width, height, list.len() as u32],
        }
    }
    // end snippet: uniform-fill
}

pub struct Tracer {
    pipeline: wgpu::RenderPipeline,
    uniforms: wgpu::Buffer,
    bindings_layout: wgpu::BindGroupLayout,
    /// Present once a maze has been uploaded.
    bindings: Option<wgpu::BindGroup>,
    /// One byte per tile, rewritten every frame: the state of each lamp.
    lamp_texture: Option<wgpu::Texture>,
    /// The same for the refills on the walls.
    fixture_texture: Option<wgpu::Texture>,
    /// Burn marks and sparks.
    effects: wgpu::Buffer,
    /// Biobots, glow sticks and bolts.
    creatures: wgpu::Buffer,
    output: wgpu::Texture,
}

impl Tracer {
    // snippet: trace-pipeline
    pub fn new(gpu: &Gpu, width: u32, height: u32) -> Self {
        let device = &gpu.device;
        // The hand and gun are written in a file of their own.
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("trace"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let bindings_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("trace"),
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
                        sample_type: wgpu::TextureSampleType::Uint,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 2,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Uint,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Uint,
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 4,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 5,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                    count: None,
                },
            ],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("trace"),
            bind_group_layouts: &[Some(&bindings_layout)],
            immediate_size: 0,
        });
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("trace"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vertex"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fragment"),
                compilation_options: Default::default(),
                targets: &[Some(OUTPUT_FORMAT.into())],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview_mask: None,
            cache: None,
        });
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("frame"),
            size: size_of::<FrameUniforms>() as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let effects = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("effects"),
            size: size_of::<EffectsData>() as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let creatures = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("creatures"),
            size: size_of::<CreatureData>() as u64,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let output = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("traced image"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: OUTPUT_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        Self {
            pipeline,
            uniforms,
            bindings_layout,
            bindings: None,
            lamp_texture: None,
            fixture_texture: None,
            effects,
            creatures,
            output,
        }
    }
    // end snippet: trace-pipeline

    /// The image at the internal resolution.
    pub fn output(&self) -> &wgpu::Texture {
        &self.output
    }

    // snippet: maze-upload
    /// Uploads the grid as a texture with one byte per tile.
    pub fn set_maze(&mut self, gpu: &Gpu, maze: &Maze) {
        let n = maze.size().tiles();
        let size = wgpu::Extent3d {
            width: n,
            height: n,
            depth_or_array_layers: 1,
        };
        let texture = gpu.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("maze"),
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::R8Uint,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let codes: Vec<u8> = maze.tiles().iter().map(|tile| tile.code()).collect();
        gpu.queue.write_texture(
            texture.as_image_copy(),
            &codes,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(n),
                rows_per_image: None,
            },
            size,
        );
        let view = texture.create_view(&Default::default());
        // Lamps and refills change every frame, so each gets a texture of
        // its own.
        let changing = |label| {
            gpu.device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size,
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::R8Uint,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            })
        };
        let (lamp_texture, fixture_texture) = (changing("lamps"), changing("fixtures"));
        let lamp_view = lamp_texture.create_view(&Default::default());
        let fixture_view = fixture_texture.create_view(&Default::default());
        self.lamp_texture = Some(lamp_texture);
        self.fixture_texture = Some(fixture_texture);
        self.bindings = Some(gpu.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("trace"),
            layout: &self.bindings_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.uniforms.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(&lamp_view),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&fixture_view),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: self.effects.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 5,
                    resource: self.creatures.as_entire_binding(),
                },
            ],
        }));
    }
    // end snippet: maze-upload

    /// Records the tracing of one frame. `set_maze` must have been called.
    pub fn render(&self, gpu: &Gpu, encoder: &mut wgpu::CommandEncoder, game: &Game, view: &View) {
        let size = self.output.size();
        let uniforms = FrameUniforms::new(game, view, size.width, size.height);
        let n = game.maze.size().tiles();
        let upload = |texture: &wgpu::Texture, bytes: &[u8]| {
            gpu.queue.write_texture(
                texture.as_image_copy(),
                bytes,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(n),
                    rows_per_image: None,
                },
                wgpu::Extent3d {
                    width: n,
                    height: n,
                    depth_or_array_layers: 1,
                },
            );
        };
        let mut bytes = Vec::new();
        if let Some(texture) = &self.lamp_texture {
            game.lamp_states(&mut bytes);
            upload(texture, &bytes);
        }
        if let Some(texture) = &self.fixture_texture {
            game.fixtures(&mut bytes);
            upload(texture, &bytes);
        }
        let effects = EffectsData::new(game, view.alpha);
        gpu.queue
            .write_buffer(&self.effects, 0, bytemuck::bytes_of(&*effects));
        let creatures = CreatureData::new(game, view.alpha);
        gpu.queue
            .write_buffer(&self.creatures, 0, bytemuck::bytes_of(&*creatures));
        self.render_uniforms(gpu, encoder, &uniforms);
    }

    // snippet: trace-pass
    pub fn render_uniforms(
        &self,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        uniforms: &FrameUniforms,
    ) {
        gpu.queue
            .write_buffer(&self.uniforms, 0, bytemuck::bytes_of(uniforms));
        let target = self.output.create_view(&Default::default());
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("trace"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &target,
                depth_slice: None,
                resolve_target: None,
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
        if let Some(bindings) = &self.bindings {
            pass.set_pipeline(&self.pipeline);
            pass.set_bind_group(0, bindings, &[]);
            pass.draw(0..3, 0..1);
        }
    }
    // end snippet: trace-pass
}

#[cfg(test)]
mod tests {
    use super::*;
    use game_core::{GameOptions, MazeSize, Player};

    const VIEW: View = View {
        alpha: 1.0,
        dust: false,
    };

    fn camera(game: &Game) -> FrameUniforms {
        FrameUniforms::new(game, &VIEW, 160, 90)
    }

    fn with_countdown(seconds: u32) -> Game {
        Game::with_options(
            42,
            MazeSize::default(),
            GameOptions {
                countdown_seconds: Some(seconds),
                ..GameOptions::default()
            },
        )
    }

    #[test]
    fn the_camera_is_still_until_the_last_minute() {
        let game = with_countdown(600);
        let forward = game.player.view_direction();
        let seen = camera(&game).camera_forward;
        assert_eq!(seen[..3], [forward.x, forward.y, forward.z]);
        assert_eq!(
            camera(&game).camera_position[1],
            Player::eye_at(game.player.position).y
        );
    }

    #[test]
    fn near_the_end_the_camera_shakes_and_the_player_does_not() {
        let mut game = with_countdown(2);
        game.tick(Default::default());
        let (position, yaw) = (game.player.position, game.player.yaw);
        let still = camera(&with_countdown(600));
        let shaken = camera(&game);
        assert_ne!(shaken.camera_forward[..3], still.camera_forward[..3]);
        assert_ne!(shaken.camera_position[..3], still.camera_position[..3]);
        assert_eq!((game.player.position, game.player.yaw), (position, yaw));
    }

    #[test]
    fn the_picture_follows_the_lantern_of_the_game() {
        let mut game = with_countdown(600);
        assert_eq!(camera(&game).lantern_position[3], 1.0);
        game.tick(game_core::Input {
            toggle_lantern: true,
            ..Default::default()
        });
        assert_eq!(camera(&game).lantern_position[3], 0.0);
    }

    #[test]
    fn the_structs_have_the_size_the_shader_expects() {
        assert_eq!(size_of::<FrameUniforms>(), 46 * 16);
        assert_eq!(size_of::<EffectsData>(), 3 * 16 + (64 + 128) * 32);
    }

    /// A shot flies along the ray of the pixel in the middle of the picture,
    /// shaken or not.
    #[test]
    fn a_shot_follows_the_middle_of_the_picture() {
        for countdown in [600, 20] {
            let mut game = with_countdown(countdown);
            game.player.pitch = -0.2;
            for _ in 0..12 * 60 {
                game.tick(Default::default());
            }
            let seen = camera(&game);
            game.tick(game_core::Input {
                fire: true,
                ..Default::default()
            });
            let shot = game.arms().last_shot().expect("no shot");
            let three = |v: [f32; 4]| Vec3::new(v[0], v[1], v[2]);
            assert!(shot.origin.distance(three(seen.camera_position)) < 1e-5);
            assert!(shot.direction.distance(three(seen.camera_forward)) < 1e-5);
        }
    }

    /// Shaking tilts the view a little. It must never turn it over.
    #[test]
    fn shaking_never_turns_the_picture_over() {
        let calm = camera(&with_countdown(600));
        // The last seconds and the whole break-up, tick by tick.
        let mut game = with_countdown(20);
        for tick in 0..(20 + 4) * 60 {
            game.tick(Default::default());
            let shaken = camera(&game);
            let along = |a: [f32; 4], b: [f32; 4]| {
                let (a, b) = (Vec3::new(a[0], a[1], a[2]), Vec3::new(b[0], b[1], b[2]));
                a.normalize().dot(b.normalize())
            };
            assert!(shaken.camera_up[1] > 0.0, "upside down at tick {tick}");
            assert!(
                along(shaken.camera_up, calm.camera_up) > 0.98,
                "tick {tick}"
            );
            assert!(
                along(shaken.camera_right, calm.camera_right) > 0.98,
                "mirrored at tick {tick}"
            );
        }
    }
}
