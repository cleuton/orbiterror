// Copies a texture onto the current viewport.

// snippet: present-shader
@group(0) @binding(0) var picture: texture_2d<f32>;
@group(0) @binding(1) var picture_sampler: sampler;

struct Corner {
    @builtin(position) position: vec4<f32>,
    @location(0) uv: vec2<f32>,
}

@vertex
fn vertex(@builtin(vertex_index) index: u32) -> Corner {
    let uv = vec2<f32>(f32((index << 1u) & 2u), f32(index & 2u));
    let position = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, 0.0, 1.0);
    return Corner(position, uv);
}

@fragment
fn fragment(corner: Corner) -> @location(0) vec4<f32> {
    return textureSample(picture, picture_sampler, corner.uv);
}

@fragment
fn fragment_to_srgb(corner: Corner) -> @location(0) vec4<f32> {
    let colour = textureSample(picture, picture_sampler, corner.uv);
    return vec4<f32>(pow(colour.rgb, vec3<f32>(2.2)), colour.a);
}
// end snippet: present-shader

// snippet: heat-glow
// The heat of the last minute: a red-orange tint, nothing in the middle of the
// picture and strongest in the corners. The stronger it is, the further in it
// reaches.
@group(0) @binding(2) var<uniform> heat: vec4<f32>; // x: strength, 0 to 1

const HEAT_COLOUR: vec3<f32> = vec3<f32>(1.0, 0.27, 0.04);

fn heat_alpha(uv: vec2<f32>) -> f32 {
    // 0 in the middle, 1 in the corners.
    let out = length(uv * 2.0 - 1.0) / sqrt(2.0);
    let reach = 0.3 + heat.x * 0.6;
    return heat.x * smoothstep(1.0 - reach, 1.0, out);
}

@fragment
fn fragment_glow(corner: Corner) -> @location(0) vec4<f32> {
    return vec4<f32>(HEAT_COLOUR, heat_alpha(corner.uv));
}

@fragment
fn fragment_glow_to_srgb(corner: Corner) -> @location(0) vec4<f32> {
    return vec4<f32>(pow(HEAT_COLOUR, vec3<f32>(2.2)), heat_alpha(corner.uv));
}
// end snippet: heat-glow

// snippet: death-shader
// The end of the astronaut: the visor flashes, burns in dark patches, and red
// closes in from the edges until nothing else is left.
struct Death {
    flash: vec4<f32>,            // colour, strength
    shape: vec4<f32>,            // burnt share, clear radius
}

@group(0) @binding(3) var<uniform> death: Death;

const BLOOD_RED: vec3<f32> = vec3<f32>(0.50, 0.015, 0.0);

fn speckle(p: vec2<f32>) -> f32 {
    let corner = floor(p);
    let f = fract(p);
    let blend = f * f * (3.0 - 2.0 * f);
    var values = array<f32, 4>(0.0, 0.0, 0.0, 0.0);
    for (var i = 0; i < 4; i++) {
        let c = corner + vec2<f32>(f32(i & 1), f32(i >> 1));
        values[i] = fract(sin(dot(c, vec2<f32>(127.1, 311.7))) * 43758.5453);
    }
    return mix(mix(values[0], values[1], blend.x), mix(values[2], values[3], blend.x), blend.y);
}

// `over` laid on top of `under`, both with the alpha in w.
fn lay(under: vec4<f32>, over: vec3<f32>, alpha: f32) -> vec4<f32> {
    let total = alpha + under.w * (1.0 - alpha);
    let colour = over * alpha + under.rgb * under.w * (1.0 - alpha);
    return vec4<f32>(colour / max(total, 1e-5), total);
}

fn death_colour(uv: vec2<f32>) -> vec4<f32> {
    var result = vec4<f32>(0.0);
    // Burns: where a noise falls under the burnt share, with a glowing rim.
    let n = 0.65 * speckle(uv * vec2<f32>(11.0, 6.0)) + 0.35 * speckle(uv * vec2<f32>(37.0, 21.0));
    let edge = death.shape.x * 0.85 - n;
    let burnt = smoothstep(0.0, 0.04, edge);
    let rim = smoothstep(-0.05, 0.0, edge) * (1.0 - burnt);
    result = lay(result, vec3<f32>(0.05, 0.015, 0.0), burnt * 0.93);
    result = lay(result, vec3<f32>(1.0, 0.42, 0.05), rim * step(0.001, death.shape.x));
    // Red, from the corners in. The middle stays clear inside `clear`.
    let out = length(uv * 2.0 - 1.0) / sqrt(2.0);
    let red = smoothstep(death.shape.y - 0.28, death.shape.y, out + 0.12 * (n - 0.5)
        * step(0.001, death.shape.y));
    result = lay(result, BLOOD_RED, red);
    return lay(result, death.flash.rgb, death.flash.w);
}

@fragment
fn fragment_death(corner: Corner) -> @location(0) vec4<f32> {
    return death_colour(corner.uv);
}

@fragment
fn fragment_death_to_srgb(corner: Corner) -> @location(0) vec4<f32> {
    let colour = death_colour(corner.uv);
    return vec4<f32>(pow(colour.rgb, vec3<f32>(2.2)), colour.a);
}
// end snippet: death-shader
