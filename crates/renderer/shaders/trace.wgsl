// One ray per pixel through a grid of square tiles.
// World: x east, y up, z south. One tile is 2 m, walls are 3 m high.

const TILE: f32 = 2.0;
const CEILING: f32 = 3.0;
const MAX_STEPS: i32 = 256;
const FAR: f32 = 1e30;

const FLOOR: u32 = 0u;
const WALL_PIPES: u32 = 2u;
const WALL_WIRES: u32 = 3u;
const WALL_VENT: u32 = 4u;
const WALL_DOOR: u32 = 5u;

const SURFACE_FLOOR: u32 = 0u;
const SURFACE_CEILING: u32 = 1u;
const SURFACE_WALL: u32 = 2u;
const SURFACE_REFILL: u32 = 3u;

// snippet: frame-struct
// One light of the list: where it is, and the colour it gives (already
// multiplied by its brightness).
struct Light {
    // w: kind, 0 exit lamp, 1 spark, 2 ceiling lamp, 3 gun flash, 4 impact,
    // 5 refill, 6 glow stick, 7 blob warning, 8 bolt, 9 bursting worm
    position: vec4<f32>,
    colour: vec4<f32>,           // w: how strongly the bulb shines when seen
}

struct Frame {
    camera_position: vec4<f32>,  // w: tangent of half the horizontal view
    camera_forward: vec4<f32>,   // w: time in seconds
    camera_right: vec4<f32>,     // w: tangent of half the vertical view
    camera_up: vec4<f32>,
    lantern_position: vec4<f32>, // w: 1 when switched on
    lantern_direction: vec4<f32>,
    lantern_cone: vec4<f32>,     // outer cosine, inner cosine, power
    lights: array<Light, 16>,
    dust: vec4<f32>,             // on (0 or 1), strength, longest ray in metres
    effects: vec4<f32>,          // seconds since the station broke up, or -1
    gun_pose: vec4<f32>,         // how far the hand is moved; w: nose up
    gun_flags: vec4<f32>,        // charged, flash strength, beam showing
    beam_start: vec4<f32>,
    beam_end: vec4<f32>,
    sizes: vec4<u32>,            // maze size, image width, image height, lights used
}

@group(0) @binding(0) var<uniform> frame: Frame;
@group(0) @binding(1) var maze: texture_2d<u32>;
// One byte per tile: 0 no lamp, 1 a dark fixture, 2 and up a lit one.
@group(0) @binding(2) var lamps: texture_2d<u32>;
// One byte per tile: 0 no refill; the side of its wall plus 1 in the low three
// bits; 8 when its little light is on; 16 when it has been taken.
@group(0) @binding(3) var fixtures: texture_2d<u32>;

// A burn mark: where, how old in ticks, which way its face looks, how large.
struct Scorch {
    point: vec4<f32>,            // w: age
    normal: vec4<f32>,           // w: radius
}

// A flying spark, drawn as a short streak.
struct Particle {
    head: vec4<f32>,             // w: brightness
    tail: vec4<f32>,
}

struct Effects {
    counts: vec4<u32>,           // burn marks, sparks
    // A box around all the sparks, so that most pixels can skip them.
    low: vec4<f32>,
    high: vec4<f32>,
    scorches: array<Scorch, 64>,
    particles: array<Particle, 128>,
}

@group(0) @binding(4) var<storage, read> effects: Effects;
// end snippet: frame-struct

struct Hit {
    distance: f32,
    position: vec3<f32>,
    normal: vec3<f32>,
    surface: u32,
    // Tile code of a wall.
    code: u32,
}

@vertex
// snippet: triangle
fn vertex(@builtin(vertex_index) index: u32) -> @builtin(position) vec4<f32> {
    // One triangle large enough to cover the whole image.
    let x = f32((index << 1u) & 2u) * 2.0 - 1.0;
    let y = f32(index & 2u) * 2.0 - 1.0;
    return vec4<f32>(x, y, 0.0, 1.0);
}
// end snippet: triangle

// snippet: grid-helpers
fn tile_at(cell: vec2<i32>) -> u32 {
    let size = i32(frame.sizes.x);
    if (any(cell < vec2<i32>(0)) || any(cell >= vec2<i32>(size))) {
        return 1u;
    }
    return textureLoad(maze, cell, 0).r;
}

// How far the ray must travel to cross one whole tile on each axis.
fn tile_delta(direction: vec2<f32>) -> vec2<f32> {
    let safe = max(abs(direction), vec2<f32>(1e-9));
    return TILE / safe;
}

// How far the ray travels to reach its first grid line on each axis.
fn first_crossing(origin: vec2<f32>, direction: vec2<f32>, delta: vec2<f32>) -> vec2<f32> {
    let inside = fract(origin / TILE);
    let ahead = select(inside, 1.0 - inside, direction >= vec2<f32>(0.0));
    return ahead * delta;
}
// end snippet: grid-helpers

// snippet: ray-box
// Where a ray is inside a box with sides along the axes: from x to y, and
// nothing when x is larger than y.
fn box_span(origin: vec3<f32>, direction: vec3<f32>, low: vec3<f32>,
            high: vec3<f32>) -> vec2<f32> {
    let safe = select(direction, vec3<f32>(1e-9), abs(direction) < vec3<f32>(1e-9));
    let a = (low - origin) / safe;
    let b = (high - origin) / safe;
    let near = min(a, b);
    let far = max(a, b);
    return vec2<f32>(max(near.x, max(near.y, near.z)), min(far.x, min(far.y, far.z)));
}
// end snippet: ray-box

// snippet: refill-box
// Out of the wall on which the refill of a tile hangs. The sides are north,
// east, south and west.
fn refill_normal(code: u32) -> vec3<f32> {
    var out = array<vec3<f32>, 4>(
        vec3<f32>(0.0, 0.0, 1.0), vec3<f32>(-1.0, 0.0, 0.0),
        vec3<f32>(0.0, 0.0, -1.0), vec3<f32>(1.0, 0.0, 0.0));
    return out[(code & 7u) - 1u];
}

const REFILL_HEIGHT: f32 = 1.2;
// Half the width, half the height and the depth of the box.
const REFILL_SIZE: vec3<f32> = vec3<f32>(0.16, 0.24, 0.09);

// The middle of the box where it touches the wall.
fn refill_centre(cell: vec2<i32>, normal: vec3<f32>) -> vec3<f32> {
    let middle = (vec2<f32>(cell) + 0.5) * TILE;
    return vec3<f32>(middle.x, REFILL_HEIGHT, middle.y) - normal * TILE * 0.5;
}

// The box of the refill in one floor tile, if there is one and the ray meets it.
fn refill_hit(cell: vec2<i32>, origin: vec3<f32>, direction: vec3<f32>) -> Hit {
    var result = Hit(FAR, vec3<f32>(0.0), vec3<f32>(0.0), SURFACE_REFILL, 0u);
    if (any(cell < vec2<i32>(0)) || any(cell >= vec2<i32>(i32(frame.sizes.x)))) {
        return result;
    }
    let code = textureLoad(fixtures, cell, 0).r;
    if (code == 0u) {
        return result;
    }
    let normal = refill_normal(code);
    let centre = refill_centre(cell, normal);
    let along = abs(vec3<f32>(normal.z, 0.0, normal.x));
    let half = along * REFILL_SIZE.x + vec3<f32>(0.0, REFILL_SIZE.y, 0.0);
    let front = centre + normal * REFILL_SIZE.z;
    let low = min(centre - half, front - half);
    let high = max(centre + half, front + half);
    let span = box_span(origin, direction, low, high);
    if (span.x > span.y || span.x <= 0.0) {
        return result;
    }
    let position = origin + direction * span.x;
    // The face that was entered is the one the point sits on.
    let from_middle = (position - (low + high) * 0.5) / ((high - low) * 0.5);
    let size = abs(from_middle);
    var face = vec3<f32>(0.0, 0.0, sign(from_middle.z));
    if (size.x >= size.y && size.x >= size.z) {
        face = vec3<f32>(sign(from_middle.x), 0.0, 0.0);
    } else if (size.y >= size.z) {
        face = vec3<f32>(0.0, sign(from_middle.y), 0.0);
    }
    result = Hit(span.x, position, face, SURFACE_REFILL, code);
    return result;
}
// end snippet: refill-box

// snippet: dda
// Walks the grid one tile boundary at a time (3D DDA). Walls fill the full
// height, so the walk happens on the floor plan and the floor or ceiling is
// just a limit on how far it may go.
fn trace(origin: vec3<f32>, direction: vec3<f32>) -> Hit {
    var plane_distance = FAR;
    var surface = SURFACE_FLOOR;
    if (direction.y < -1e-9) {
        plane_distance = origin.y / -direction.y;
    } else if (direction.y > 1e-9) {
        plane_distance = (CEILING - origin.y) / direction.y;
        surface = SURFACE_CEILING;
    }

    let delta = tile_delta(direction.xz);
    var side = first_crossing(origin.xz, direction.xz, delta);
    var cell = vec2<i32>(floor(origin.xz / TILE));
    let step = vec2<i32>(select(vec2<f32>(-1.0), vec2<f32>(1.0), direction.xz >= vec2<f32>(0.0)));

    for (var i = 0; i < MAX_STEPS; i++) {
        // A refill box stands inside the tile the ray is now crossing.
        let box = refill_hit(cell, origin, direction);
        if (box.distance < plane_distance) {
            return box;
        }
        // Cross whichever boundary comes first.
        let across_x = side.x < side.y;
        let distance = min(side.x, side.y);
        if (distance >= plane_distance) {
            break;
        }
        if (across_x) {
            side.x += delta.x;
            cell.x += step.x;
        } else {
            side.y += delta.y;
            cell.y += step.y;
        }
        let code = tile_at(cell);
        if (code != FLOOR) {
            var normal = vec3<f32>(0.0, 0.0, -f32(step.y));
            if (across_x) {
                normal = vec3<f32>(-f32(step.x), 0.0, 0.0);
            }
            return Hit(distance, origin + direction * distance, normal, SURFACE_WALL, code);
        }
    }

    var normal = vec3<f32>(0.0, 1.0, 0.0);
    if (surface == SURFACE_CEILING) {
        normal = vec3<f32>(0.0, -1.0, 0.0);
    }
    return Hit(plane_distance, origin + direction * plane_distance, normal, surface, FLOOR);
}
// end snippet: dda

// snippet: shadow
// Is there a wall between two points? Both must be between floor and ceiling.
fn blocked(from_point: vec3<f32>, to_point: vec3<f32>) -> bool {
    // Distances here are fractions of the segment: 1 means "reached the light".
    let segment = to_point.xz - from_point.xz;
    let delta = tile_delta(segment);
    var side = first_crossing(from_point.xz, segment, delta);
    var cell = vec2<i32>(floor(from_point.xz / TILE));
    let step = vec2<i32>(select(vec2<f32>(-1.0), vec2<f32>(1.0), segment >= vec2<f32>(0.0)));

    for (var i = 0; i < MAX_STEPS; i++) {
        if (min(side.x, side.y) >= 1.0) {
            return false;
        }
        if (side.x < side.y) {
            side.x += delta.x;
            cell.x += step.x;
        } else {
            side.y += delta.y;
            cell.y += step.y;
        }
        if (tile_at(cell) != FLOOR) {
            return true;
        }
    }
    return false;
}
// end snippet: shadow

// snippet: lantern
// Light reaching a surface from the helmet lantern. `surface_normal` is the
// flat face that was hit; `bumped` is the direction used for shading.
fn lantern_light(position: vec3<f32>, surface_normal: vec3<f32>, bumped: vec3<f32>) -> f32 {
    if (frame.lantern_position.w < 0.5) {
        return 0.0;
    }
    let to_light = frame.lantern_position.xyz - position;
    let distance_squared = dot(to_light, to_light);
    let towards = to_light / sqrt(distance_squared);

    // Compare the angle from the middle of the beam by its cosine.
    let along_beam = dot(-towards, frame.lantern_direction.xyz);
    let cone = smoothstep(frame.lantern_cone.x, frame.lantern_cone.y, along_beam);
    let facing = max(dot(bumped, towards), 0.0);
    // Inverse square falloff, limited very close to the lamp.
    let light = frame.lantern_cone.z * cone * facing / max(distance_squared, 0.25);

    // Rays are the expensive part: skip them where nothing would be seen.
    if (light < 0.002) {
        return 0.0;
    }
    // Start slightly off the surface, or it would shadow itself.
    if (blocked(position + surface_normal * 0.01, frame.lantern_position.xyz)) {
        return 0.0;
    }
    return light;
}
// end snippet: lantern

// snippet: point-light
// Light from a small lamp that shines every way: a spark or the exit lamp.
fn point_light(lamp: vec3<f32>, position: vec3<f32>, surface_normal: vec3<f32>,
               bumped: vec3<f32>) -> f32 {
    let to_light = lamp - position;
    // A lamp behind the face cannot light it.
    if (dot(surface_normal, to_light) <= 0.0) {
        return 0.0;
    }
    let distance_squared = dot(to_light, to_light);
    // A little light reaches faces seen edge on, such as the wall a spark
    // hangs on.
    let facing = 0.2 + 0.8 * max(dot(bumped, to_light / sqrt(distance_squared)), 0.0);
    let light = facing / max(distance_squared, 0.15);
    if (light < 0.004 || blocked(position + surface_normal * 0.01, lamp)
        || creature_between(position + surface_normal * 0.01, lamp)) {
        return 0.0;
    }
    return light;
}
// end snippet: point-light

// snippet: glow
// The bright point seen when looking straight at a lamp. It is hidden when a
// surface is nearer than the lamp.
fn glow(lamp: vec3<f32>, origin: vec3<f32>, direction: vec3<f32>, limit: f32,
        radius: f32) -> f32 {
    let along = dot(lamp - origin, direction);
    if (along <= 0.0 || along >= limit) {
        return 0.0;
    }
    // Distance by which the ray misses the lamp.
    let miss = length(lamp - (origin + direction * along));
    return 1.0 - smoothstep(0.0, radius, miss);
}
// end snippet: glow

// ---- Noise ----------------------------------------------------------------

// snippet: noise
// A repeatable random number from 0 to 1 for a whole number point.
fn hash(point: vec2<i32>) -> f32 {
    var n = bitcast<u32>(point.x) * 0x27d4eb2du ^ bitcast<u32>(point.y) * 0x165667b1u;
    n = (n ^ (n >> 15u)) * 0x2c1b3c6du;
    n = (n ^ (n >> 13u)) * 0x297a2d39u;
    n = n ^ (n >> 16u);
    return f32(n >> 8u) / 16777216.0;
}

// Random values on the grid corners, blended smoothly in between.
fn value_noise(p: vec2<f32>) -> f32 {
    let corner = vec2<i32>(floor(p));
    let f = fract(p);
    let blend = f * f * (3.0 - 2.0 * f);
    let top = mix(hash(corner), hash(corner + vec2<i32>(1, 0)), blend.x);
    let bottom = mix(hash(corner + vec2<i32>(0, 1)), hash(corner + vec2<i32>(1, 1)), blend.x);
    return mix(top, bottom, blend.y);
}

// Layers of noise, each twice as fine and half as strong. Result 0 to 1.
fn layered_noise(p: vec2<f32>) -> f32 {
    var sum = 0.0;
    var strength = 0.5;
    var q = p;
    for (var i = 0; i < 4; i++) {
        sum += strength * value_noise(q);
        q = q * 2.03 + vec2<f32>(17.1, 9.2);
        strength *= 0.5;
    }
    return sum / 0.9375;
}

// The same idea in three dimensions, for dust that drifts through the air.
fn hash3(point: vec3<i32>) -> f32 {
    var n = bitcast<u32>(point.x) * 0x27d4eb2du ^ bitcast<u32>(point.y) * 0x165667b1u
        ^ bitcast<u32>(point.z) * 0x9e3779b1u;
    n = (n ^ (n >> 15u)) * 0x2c1b3c6du;
    n = (n ^ (n >> 13u)) * 0x297a2d39u;
    n = n ^ (n >> 16u);
    return f32(n >> 8u) / 16777216.0;
}


// end snippet: noise

// snippet: value-noise-3d
fn value_noise_3d(p: vec3<f32>) -> f32 {
    let corner = vec3<i32>(floor(p));
    let f = fract(p);
    let blend = f * f * (3.0 - 2.0 * f);
    var plane = array<f32, 2>(0.0, 0.0);
    for (var z = 0; z < 2; z++) {
        let top = mix(hash3(corner + vec3<i32>(0, 0, z)), hash3(corner + vec3<i32>(1, 0, z)), blend.x);
        let bottom = mix(hash3(corner + vec3<i32>(0, 1, z)), hash3(corner + vec3<i32>(1, 1, z)), blend.x);
        plane[z] = mix(top, bottom, blend.y);
    }
    return mix(plane[0], plane[1], blend.z);
}
// end snippet: value-noise-3d

// ---- Materials ------------------------------------------------------------

const STEEL: vec3<f32> = vec3<f32>(0.34, 0.33, 0.30);
const PAINT: vec3<f32> = vec3<f32>(0.30, 0.35, 0.29);
const RUST_DARK: vec3<f32> = vec3<f32>(0.16, 0.06, 0.025);
const RUST_LIGHT: vec3<f32> = vec3<f32>(0.48, 0.21, 0.06);
const LAMP_COLOUR: vec3<f32> = vec3<f32>(1.0, 0.84, 0.58);

// snippet: material-types
struct Material {
    colour: vec3<f32>,
    normal: vec3<f32>,
    // How much of the surface is rust, 0 to 1. Rust is dull.
    rust: f32,
    // 0 is a mirror, 1 is chalk.
    roughness: f32,
    // 1 for bare metal, which shines; 0 for paint and plastic.
    metal: f32,
    // Light the surface gives off by itself, such as a lamp.
    emission: vec3<f32>,
}

fn make_material(colour: vec3<f32>, normal: vec3<f32>, rust: f32, roughness: f32,
                 metal: f32) -> Material {
    return Material(colour, normal, rust, roughness, metal, vec3<f32>(0.0));
}

// A point on a wall face. `u` runs along the face and `v` up it, in metres.
struct Face {
    u: f32,
    v: f32,
    // Unit vector in the direction of growing `u`.
    along: vec3<f32>,
    normal: vec3<f32>,
    // Which tile face this is, so that no two walls rust alike.
    seed: vec2<f32>,
    // 1 close up, 0 far away: how much fine detail to keep.
    detail: f32,
}
// end snippet: material-types

// snippet: weathering
fn rust_colour(p: vec2<f32>) -> vec3<f32> {
    return mix(RUST_DARK, RUST_LIGHT, value_noise(p * 23.0));
}

// 1 inside a line of the given half width around zero.
fn line(distance: f32, half_width: f32) -> f32 {
    return 1.0 - smoothstep(half_width * 0.6, half_width, abs(distance));
}

// Painted steel with patches of rust and streaks running down.
// The result holds the colour in xyz and the share of rust in w.
fn weathered(face: Face, paint: vec3<f32>) -> vec4<f32> {
    let p = vec2<f32>(face.u, face.v) + face.seed;
    let grain = mix(0.5, value_noise(p * 40.0), face.detail);
    var colour = paint * (0.75 + 0.5 * grain);
    // Rust gathers low down, where water would sit.
    let patches = layered_noise(p * 2.2) + 0.18 * (1.0 - face.v / CEILING);
    let rusty_patch = smoothstep(0.55, 0.72, patches);
    colour = mix(colour, rust_colour(p), rusty_patch);
    // Stretching the noise downwards turns blobs into streaks.
    let streak = layered_noise(vec2<f32>(p.x * 9.0, p.y * 0.7));
    let streaks = 0.7 * smoothstep(0.58, 0.8, streak);
    colour = mix(colour, rust_colour(p * 0.5), streaks);
    return vec4<f32>(colour, max(rusty_patch, streaks));
}
// end snippet: weathering

// snippet: rivets
// Riveted panels, one metre wide and one and a half high.
fn panel_wall(face: Face) -> Material {
    let worn = weathered(face, PAINT);
    var colour = worn.rgb;
    var normal = face.normal;
    // Where the paint has chipped off and no rust has come, bare steel shows.
    let chip = smoothstep(0.64, 0.72, value_noise((vec2<f32>(face.u, face.v) + face.seed) * 5.0 + 7.0))
        * (1.0 - worn.a);
    colour = mix(colour, STEEL * 1.15, chip);
    var bare = chip;
    let panel = vec2<f32>(1.0, 1.5);
    let local = fract(vec2<f32>(face.u, face.v) / panel) * panel;
    // Distance to the nearest panel edge on each axis.
    let edge = min(local, panel - local);
    colour *= 1.0 - 0.75 * line(min(edge.x, edge.y), 0.018);

    // Rivets every quarter metre, in a row just inside each edge.
    let spacing = 0.25;
    let nearest = (fract(local / spacing) - 0.5) * spacing;
    var offset = vec2<f32>(nearest.x, edge.y - 0.075);
    if (edge.x < edge.y) {
        offset = vec2<f32>(edge.x - 0.075, nearest.y);
    }
    // A rivet is a dome: its surface leans away from its centre.
    let radius = 0.03;
    let r = length(offset) / radius;
    if (r < 1.0) {
        var lean = offset / radius;
        if (edge.x < edge.y) {
            lean.x *= select(-1.0, 1.0, local.x < panel.x * 0.5);
        } else {
            lean.y *= select(-1.0, 1.0, local.y < panel.y * 0.5);
        }
        let dome = face.along * lean.x + vec3<f32>(0.0, lean.y, 0.0);
        normal = normalize(face.normal + dome * 1.2 * face.detail);
        colour = mix(colour, STEEL * 1.3, 0.6 * face.detail);
        bare = max(bare, face.detail * (1.0 - worn.a));
    }
    return make_material(colour, normal, worn.a, mix(0.75, 0.3, bare), bare);
}
// end snippet: rivets

// snippet: pipes
// Horizontal pipes. Only the shading direction is bent to look round: the
// wall itself stays flat.
fn pipe_wall(face: Face) -> Material {
    var material = panel_wall(face);
    // x: height of the middle, y: radius.
    var pipes = array<vec2<f32>, 3>(
        vec2<f32>(0.55, 0.16), vec2<f32>(0.95, 0.09), vec2<f32>(2.35, 0.20));
    for (var i = 0; i < 3; i++) {
        let across = (face.v - pipes[i].x) / pipes[i].y;
        if (abs(across) < 1.0) {
            let out = sqrt(1.0 - across * across);
            material.normal = normalize(face.normal * out + vec3<f32>(0.0, across, 0.0));
            var metal = STEEL;
            if (i == 1) {
                metal = vec3<f32>(0.45, 0.24, 0.10);
            }
            let worn = weathered(face, metal);
            material.colour = worn.rgb * (0.55 + 0.45 * out);
            material.rust = worn.a;
            material.roughness = 0.35;
            material.metal = 1.0;
            // A collar joins two lengths of pipe.
            if (line(fract(face.u * 0.9 + f32(i) * 0.37) - 0.5, 0.05) > 0.5) {
                material.colour *= 0.5;
            }
        } else if (across < -1.0 && across > -1.5) {
            // Grime under each pipe.
            material.colour *= 0.55;
        }
    }
    return material;
}
// end snippet: pipes

// snippet: wires
// A torn opening in the middle of the face, with cables hanging out of it.
fn wire_wall(face: Face) -> Material {
    var material = panel_wall(face);
    // Middle of the tile.
    let x = face.u - TILE * 0.5;
    let ragged = 0.22 * (layered_noise(vec2<f32>(face.u, face.v) * 7.0 + face.seed) - 0.5);
    let hole = max(abs(x) - 0.5, abs(face.v - 2.05) - 0.62) + ragged;
    if (hole < 0.0) {
        material = make_material(vec3<f32>(0.008, 0.007, 0.006), face.normal, 0.0, 1.0, 0.0);
    } else if (hole < 0.05) {
        // Bright bent metal along the tear.
        material.colour = STEEL * 1.4;
        material.rust = 0.0;
        material.roughness = 0.25;
        material.metal = 1.0;
    }

    var insulation = array<vec3<f32>, 4>(
        vec3<f32>(0.45, 0.05, 0.03), vec3<f32>(0.55, 0.40, 0.04),
        vec3<f32>(0.04, 0.04, 0.05), vec3<f32>(0.05, 0.16, 0.35));
    for (var i = 0; i < 4; i++) {
        let n = f32(i);
        let random = value_noise(face.seed + vec2<f32>(n * 5.7, 0.5));
        // Each cable drops from above, swinging to one side as it goes down.
        let bottom = 1.15 + random * 1.1;
        if (face.v > bottom && face.v < 2.75) {
            let drop = 2.75 - face.v;
            let middle = (n - 1.5) * 0.22 + (random - 0.5) * 0.5 * drop * drop
                + 0.04 * sin(drop * 7.0 + n * 2.0);
            let across = (x - middle) / 0.022;
            if (abs(across) < 1.0) {
                let out = sqrt(1.0 - across * across);
                material.normal = normalize(face.normal * out + face.along * across);
                material.colour = insulation[i];
                material.rust = 0.0;
                material.roughness = 0.4;
                material.metal = 0.0;
                // Bare copper at the broken end.
                if (face.v < bottom + 0.07) {
                    material.colour = vec3<f32>(0.85, 0.42, 0.15);
                    material.roughness = 0.3;
                    material.metal = 1.0;
                }
            }
        }
    }
    return material;
}
// end snippet: wires

// snippet: vent
// A louvred grille in a steel frame.
fn vent_wall(face: Face) -> Material {
    var material = panel_wall(face);
    let centred = vec2<f32>(face.u - TILE * 0.5, face.v - 1.75);
    let outside = max(abs(centred.x) - 0.6, abs(centred.y) - 0.45);
    if (outside < 0.0) {
        // Each slat tilts, and a dark gap sits under it.
        let slat = fract(centred.y / 0.13);
        if (slat < 0.35) {
            material = make_material(vec3<f32>(0.015), face.normal, 0.0, 1.0, 0.0);
        } else {
            let tilt = (slat - 0.65) * 2.2 * face.detail;
            let worn = weathered(face, STEEL);
            material.normal = normalize(face.normal + vec3<f32>(0.0, tilt, 0.0));
            material.colour = worn.rgb;
            material.rust = worn.a;
            material.roughness = 0.4;
            material.metal = 1.0;
        }
    } else if (outside < 0.07) {
        let worn = weathered(face, STEEL * 1.2);
        material.colour = worn.rgb;
        material.rust = worn.a;
        material.roughness = 0.4;
        material.metal = 1.0;
        material.normal = face.normal;
    }
    return material;
}
// end snippet: vent

// snippet: door
// The shuttle bay airlock: a heavy two leaf door in a frame.
fn door_wall(face: Face) -> Material {
    let x = face.u - TILE * 0.5;
    let worn = weathered(face, vec3<f32>(0.46, 0.46, 0.43));
    var colour = worn.rgb;
    // Painted stripes are not metal; the leaves are.
    var metal = 1.0;
    // Frame around the door, with warning stripes.
    let frame_distance = max(abs(x) - 0.76, face.v - 2.55);
    if (frame_distance > 0.0) {
        let stripe = step(0.5, fract((face.u + face.v) * 3.0));
        colour = mix(vec3<f32>(0.03), vec3<f32>(0.75, 0.55, 0.04), stripe);
        colour *= 0.7 + 0.3 * value_noise(vec2<f32>(face.u, face.v) * 30.0);
        metal = 0.0;
    } else if (frame_distance > -0.05) {
        colour = vec3<f32>(0.04);
    } else {
        // The seam where the two leaves meet, and ribs across them.
        colour *= 1.0 - 0.9 * line(x, 0.018);
        colour *= 1.0 - 0.5 * line(fract(face.v / 0.6) - 0.5, 0.025);
        // A small round window onto the dark bay.
        let window = length(vec2<f32>(x + 0.36, face.v - 1.75));
        if (window < 0.17) {
            colour = vec3<f32>(0.01, 0.015, 0.025);
        } else if (window < 0.23) {
            colour = STEEL * 1.4;
        }
    }
    return make_material(colour, face.normal, worn.a, 0.5, metal);
}
// end snippet: door

// snippet: wall-face
fn wall_face(hit: Hit) -> Face {
    // Choose `along` so that `u` grows to the right as seen from the front.
    let along = vec3<f32>(hit.normal.z, 0.0, -hit.normal.x);
    let distance_along = dot(hit.position, along);
    let tile = floor(distance_along / TILE);
    let line_across = floor(dot(hit.position, hit.normal) / TILE + 0.5);
    return Face(
        distance_along - tile * TILE,
        hit.position.y,
        along,
        hit.normal,
        vec2<f32>(tile * 3.7 + hit.normal.x * 11.0, line_across * 5.3 + hit.normal.z * 13.0),
        detail_at(hit.distance),
    );
}

fn wall_material(hit: Hit) -> Material {
    let face = wall_face(hit);
    switch hit.code {
        case WALL_PIPES: { return pipe_wall(face); }
        case WALL_WIRES: { return wire_wall(face); }
        case WALL_VENT: { return vent_wall(face); }
        case WALL_DOOR: { return door_wall(face); }
        default: { return panel_wall(face); }
    }
}
// end snippet: wall-face

// snippet: grating
// A steel grating: bars with dark gaps, inside a solid frame around each tile.
fn floor_material(hit: Hit) -> Material {
    let p = hit.position.xz;
    let detail = detail_at(hit.distance);
    let up = vec3<f32>(0.0, 1.0, 0.0);
    var colour = STEEL * (0.5 + 0.5 * layered_noise(p * 3.0));
    let rust = smoothstep(0.5, 0.75, layered_noise(p * 1.3));
    colour = mix(colour, rust_colour(p), rust);

    let in_tile = fract(p / TILE) * TILE;
    let edge = min(in_tile, TILE - in_tile);
    if (min(edge.x, edge.y) > 0.12) {
        let cell = abs(fract(p / vec2<f32>(0.125, 0.25)) - 0.5);
        let gap = step(cell.x, 0.3) * step(cell.y, 0.42);
        // Far away the pattern would shimmer, so use its average instead.
        colour *= 1.0 - 0.9 * mix(0.5, gap, detail);
    } else {
        colour *= 1.0 - 0.7 * line(min(edge.x, edge.y) - 0.12, 0.015);
    }
    return make_material(colour, up, rust, 0.4, 1.0);
}
// end snippet: grating

// snippet: ceiling
// Dark plates held by ribs, with two conduits running overhead.
fn ceiling_material(hit: Hit) -> Material {
    let p = hit.position.xz;
    let down = vec3<f32>(0.0, -1.0, 0.0);
    var colour = STEEL * (0.35 + 0.4 * layered_noise(p * 2.5));
    let rust = smoothstep(0.55, 0.8, layered_noise(p * 1.1 + 31.0));
    colour = mix(colour, rust_colour(p), rust);
    var normal = down;
    var rust_here = rust;
    var metal = 0.6;
    var roughness = 0.6;

    let rib = (fract(p / 1.0) - 0.5);
    if (abs(rib.x) < 0.07) {
        normal = normalize(down + vec3<f32>(rib.x / 0.07, 0.0, 0.0) * 0.8);
        colour *= 1.35;
    } else if (abs(rib.x) < 0.1) {
        colour *= 0.4;
    }
    // Conduits at fixed places across each tile.
    let across = (fract(p.y / TILE) * TILE - 0.45) / 0.09;
    let second = (fract(p.y / TILE) * TILE - 1.5) / 0.05;
    for (var i = 0; i < 2; i++) {
        let c = select(second, across, i == 0);
        if (abs(c) < 1.0) {
            let out = sqrt(1.0 - c * c);
            normal = normalize(down * out + vec3<f32>(0.0, 0.0, c));
            colour = vec3<f32>(0.20, 0.14, 0.09) * (0.6 + 0.4 * out);
            rust_here = 0.0;
            metal = 1.0;
            roughness = 0.45;
        }
    }

    // A lamp fixture in the middle of the tile. Its state comes from the
    // lamp texture: dark housing, or a glowing panel as bright as the lamp.
    let state = textureLoad(lamps, vec2<i32>(floor(p / TILE)), 0).r;
    var emission = vec3<f32>(0.0);
    if (state > 0u) {
        let local = (fract(p / TILE) - 0.5) * TILE;
        if (abs(local.x) < 0.45 && abs(local.y) < 0.25) {
            colour = vec3<f32>(0.07, 0.07, 0.065);
            normal = down;
            rust_here = 0.0;
            metal = 1.0;
            roughness = 0.5;
            if (state >= 2u) {
                emission = LAMP_COLOUR * 3.0 * f32(state - 2u) / 253.0;
            }
        }
    }
    var result = make_material(colour, normal, rust_here, roughness, metal);
    result.emission = emission;
    return result;
}
// end snippet: ceiling

// snippet: refill-material
const TEAL: vec3<f32> = vec3<f32>(0.10, 0.95, 0.80);

// An old charge cell in a steel bracket, with a little lamp above it. Once
// taken, only the bracket is left.
fn refill_material(hit: Hit) -> Material {
    let cell = vec2<i32>(floor(hit.position.xz / TILE));
    let out = refill_normal(hit.code);
    let from_centre = hit.position - refill_centre(cell, out);
    let u = dot(from_centre, vec3<f32>(out.z, 0.0, -out.x));
    let v = from_centre.y;
    let grain = value_noise(vec2<f32>(u, v) * 60.0);
    var result = make_material(vec3<f32>(0.07, 0.085, 0.06) * (0.7 + 0.6 * grain), hit.normal,
                               0.2, 0.55, 0.7);
    // The side faces are plain casing.
    if (dot(hit.normal, out) < 0.5) {
        return result;
    }
    if (max(abs(u) - 0.13, abs(v) - 0.21) > 0.0) {
        result.colour = vec3<f32>(0.16, 0.10, 0.035);
        result.metal = 1.0;
        result.roughness = 0.35;
    }
    let slot = abs(u) < 0.075 && v > -0.18 && v < 0.08;
    if ((hit.code & 16u) != 0u) {
        // Empty: the dark hollow where the cell sat, and two clips.
        if (slot) {
            result = make_material(vec3<f32>(0.01), hit.normal, 0.0, 1.0, 0.0);
            if (abs(v + 0.05) > 0.09 && abs(u) > 0.04) {
                result = make_material(STEEL, hit.normal, 0.0, 0.3, 1.0);
            }
        }
        return result;
    }
    if (slot) {
        let round = sqrt(max(1.0 - (u / 0.075) * (u / 0.075), 0.0));
        result = make_material(vec3<f32>(0.02, 0.14, 0.12) * (0.4 + 0.6 * round), hit.normal,
                               0.0, 0.15, 1.0);
        if (abs(v + 0.05) > 0.095 || abs(v + 0.05) < 0.012) {
            result = make_material(vec3<f32>(0.18, 0.19, 0.20), hit.normal, 0.0, 0.3, 1.0);
        }
    }
    let lamp = length(vec2<f32>(u, v - 0.15));
    if (lamp < 0.045) {
        result = make_material(vec3<f32>(0.02, 0.07, 0.06), hit.normal, 0.0, 0.2, 1.0);
        if ((hit.code & 8u) != 0u) {
            result.emission = TEAL * 4.0 * (1.0 - 0.6 * lamp / 0.045);
        }
    }
    return result;
}
// end snippet: refill-material

// snippet: choose-material
// 1 up close, falling to 0 where fine patterns become smaller than a pixel.
fn detail_at(distance: f32) -> f32 {
    return 1.0 - smoothstep(5.0, 14.0, distance);
}

fn material(hit: Hit) -> Material {
    if (hit.surface == SURFACE_FLOOR) {
        return floor_material(hit);
    }
    if (hit.surface == SURFACE_CEILING) {
        return ceiling_material(hit);
    }
    if (hit.surface == SURFACE_REFILL) {
        return refill_material(hit);
    }
    return wall_material(hit);
}
// end snippet: choose-material

// ---- Picture --------------------------------------------------------------

const DUST_STEPS: i32 = 16;
const DESTRUCTION_SECONDS: f32 = 4.0;

// snippet: specular
// The bright spot on smooth metal where a light is mirrored towards the eye.
// Rust and paint are rough, and get none. Returns 0 to 1.
fn highlight(surface: Material, to_light: vec3<f32>, to_eye: vec3<f32>) -> f32 {
    let shiny = surface.metal * (1.0 - surface.roughness) * (1.0 - surface.rust);
    if (shiny < 0.01) {
        return 0.0;
    }
    let halfway = normalize(to_light + to_eye);
    let sharpness = mix(8.0, 96.0, 1.0 - surface.roughness);
    return shiny * pow(max(dot(surface.normal, halfway), 0.0), sharpness);
}
// end snippet: specular

// snippet: dust
// Dust floating in the lantern beam, seen by walking along the view ray in
// 16 steps up to whatever it hits. At each step: is the point inside the cone,
// is the light blocked, how thick is the dust there? The start is shifted by
// a different amount at every pixel and every frame, so that the steps do not
// show as bands.
fn dust_light(origin: vec3<f32>, direction: vec3<f32>, limit: f32, pixel: vec2<f32>) -> f32 {
    if (frame.dust.x < 0.5 || frame.lantern_position.w < 0.5) {
        return 0.0;
    }
    let range = min(limit, frame.dust.z);
    let length_of_step = range / f32(DUST_STEPS);
    let time = frame.camera_forward.w;
    let jitter = hash(vec2<i32>(pixel) + vec2<i32>(i32(time * 60.0) % 997, 31));
    var sum = 0.0;
    for (var i = 0; i < DUST_STEPS; i++) {
        let along_ray = (f32(i) + jitter) * length_of_step;
        let point = origin + direction * along_ray;
        let to_point = point - frame.lantern_position.xyz;
        let distance_squared = dot(to_point, to_point);
        let along_beam = dot(to_point / sqrt(distance_squared), frame.lantern_direction.xyz);
        let cone = smoothstep(frame.lantern_cone.x, frame.lantern_cone.y, along_beam);
        // Dust right in front of the eye would blind us, so it fades in over
        // the first couple of metres, and the light is not allowed to grow
        // without limit very near the lantern.
        let near = smoothstep(0.4, 2.5, along_ray);
        let light = frame.lantern_cone.z * cone * near / max(distance_squared, 4.0);
        if (light < 0.01 || blocked(frame.lantern_position.xyz, point)) {
            continue;
        }
        // Slow drifting specks: noise that is carried along a little with time.
        let drift = vec3<f32>(time * 0.05, time * -0.03, time * 0.04);
        let thickness = 0.15 + 0.85 * smoothstep(0.35, 0.8, value_noise_3d(point * 2.2 + drift));
        sum += light * thickness * length_of_step;
    }
    return sum * frame.dust.y;
}
// end snippet: dust

// snippet: destruction-effect
// Where to look for this pixel while the station breaks up: rows of the picture
// slide sideways, more and more as time goes on.
fn torn(pixel: vec2<f32>, size: vec2<f32>, seconds: f32) -> vec2<f32> {
    let progress = clamp(seconds / DESTRUCTION_SECONDS, 0.0, 1.0);
    let band = i32(floor(pixel.y / (size.y * 0.04)));
    let moment = i32(floor(seconds * 14.0));
    let chance = hash(vec2<i32>(band, moment));
    if (chance < 0.1 + 0.5 * progress) {
        let slide = hash(vec2<i32>(band + 101, moment)) - 0.5;
        return vec2<f32>(pixel.x + slide * size.x * 0.5 * progress, pixel.y);
    }
    return pixel;
}

// White-orange bursts, ever stronger. Returns the colour to add.
fn flashes(seconds: f32) -> vec3<f32> {
    let progress = clamp(seconds / DESTRUCTION_SECONDS, 0.0, 1.0);
    let beat = seconds * 8.0;
    let burst = step(0.62, hash(vec2<i32>(i32(floor(beat)), 5)));
    let fading = 1.0 - fract(beat);
    return vec3<f32>(1.0, 0.62, 0.25) * burst * fading * fading * (0.15 + 1.2 * progress);
}
// end snippet: destruction-effect

// snippet: scorch-shader
const SCORCH_COOL_TICKS: f32 = 90.0;

// Burns the marks into a surface. A mark belongs to one face: it must look the
// same way and lie in the same plane, so nothing bleeds around a corner.
fn scorched(hit: Hit, surface: Material) -> Material {
    var result = surface;
    if (hit.surface == SURFACE_REFILL) {
        return result;
    }
    for (var i = 0u; i < effects.counts.x; i++) {
        let mark = effects.scorches[i];
        let offset = hit.position - mark.point.xyz;
        let radius = mark.normal.w;
        if (dot(offset, offset) > radius * radius * 2.0
            || dot(hit.normal, mark.normal.xyz) < 0.9
            || abs(dot(offset, mark.normal.xyz)) > 0.01) {
            continue;
        }
        let ragged = 0.35 * (value_noise_3d(hit.position * 37.0) - 0.5);
        let d = length(offset) / radius + ragged;
        let burnt = 1.0 - smoothstep(0.45, 1.0, d);
        result.colour = mix(result.colour, vec3<f32>(0.006, 0.005, 0.004), burnt * 0.96);
        result.metal *= 1.0 - burnt;
        result.roughness = mix(result.roughness, 1.0, burnt);
        // New marks glow, hottest in the middle, and cool down.
        let heat = clamp(1.0 - mark.point.w / SCORCH_COOL_TICKS, 0.0, 1.0);
        let core = 1.0 - smoothstep(0.1, 0.85, d);
        result.emission += vec3<f32>(2.2, 0.65, 0.08) * heat * heat * core;
    }
    return result;
}
// end snippet: scorch-shader

// snippet: beam-shader
const RAY_COLOUR: vec3<f32> = vec3<f32>(1.0, 0.32, 0.18);

// How near a view ray passes to a short line: x is the miss in metres, y how
// far along the view ray that happens.
fn pass_by(origin: vec3<f32>, direction: vec3<f32>, a: vec3<f32>, b: vec3<f32>) -> vec2<f32> {
    let u = b - a;
    let w = origin - a;
    let across = dot(direction, u);
    let denominator = dot(u, u) - across * across;
    var s = 0.0;
    if (denominator > 1e-6) {
        s = clamp((dot(u, w) - across * dot(direction, w)) / denominator, 0.0, 1.0);
    }
    let point = a + u * s;
    let t = max(dot(point - origin, direction), 0.0);
    return vec2<f32>(length(point - origin - direction * t), t);
}

// The beam of a shot: a white hot thread inside a red glow.
fn beam_light(origin: vec3<f32>, direction: vec3<f32>) -> vec3<f32> {
    if (frame.gun_flags.z < 0.5) {
        return vec3<f32>(0.0);
    }
    let near = pass_by(origin, direction, frame.beam_start.xyz, frame.beam_end.xyz);
    let width = 0.006 + near.y * 0.0012;
    let core = 1.0 - smoothstep(0.0, width, near.x);
    let halo = exp(-near.x * near.x / (width * width * 9.0));
    return vec3<f32>(5.0, 4.0, 3.2) * core + RAY_COLOUR * halo * 1.4;
}
// end snippet: beam-shader

// snippet: particle-shader
// The sparks thrown off by shots. They give light to the eye only.
fn particle_light(origin: vec3<f32>, direction: vec3<f32>, limit: f32) -> vec3<f32> {
    var sum = vec3<f32>(0.0);
    if (effects.counts.y == 0u) {
        return sum;
    }
    let span = box_span(origin, direction, effects.low.xyz, effects.high.xyz);
    if (span.x > span.y || span.y < 0.0 || span.x > limit) {
        return sum;
    }
    for (var i = 0u; i < effects.counts.y; i++) {
        let spark = effects.particles[i];
        let near = pass_by(origin, direction, spark.tail.xyz, spark.head.xyz);
        // Hidden behind whatever the ray hits first.
        if (near.y <= 0.0 || near.y > limit) {
            continue;
        }
        // Wider with distance, or far sparks would fall between the pixels.
        let width = 0.006 + near.y * 0.0014;
        let dot_of_light = 1.0 - smoothstep(0.0, width, near.x);
        // Hot metal, or drops of green goo.
        let colour = select(vec3<f32>(3.0, 1.9, 0.7), vec3<f32>(0.45, 1.7, 0.2), spark.tail.w > 0.5);
        sum += colour * dot_of_light * spark.head.w;
    }
    return sum;
}
// end snippet: particle-shader

// snippet: picture
const LANTERN_COLOUR: vec3<f32> = vec3<f32>(1.0, 0.93, 0.80);
const SPARK_COLOUR: vec3<f32> = vec3<f32>(0.55, 0.72, 1.0);
// How much of a light's diffuse amount returns as a highlight on bare metal.
const SHINE_GAIN: f32 = 2.5;

// Squeezes any brightness into the screen range, then encodes it for display.
fn to_screen(light: vec3<f32>) -> vec3<f32> {
    let mapped = light / (1.0 + light);
    return pow(mapped, vec3<f32>(1.0 / 2.2));
}







@fragment
fn fragment(@builtin(position) pixel: vec4<f32>) -> @location(0) vec4<f32> {
    let size = vec2<f32>(frame.sizes.yz);
    let breaking = frame.effects.x >= 0.0;
    var spot = pixel.xy;
    if (breaking) {
        spot = torn(spot, size, frame.effects.x);
    }
    // -1 to 1 across the image, with y pointing up.
    let screen = (spot / size * 2.0 - 1.0) * vec2<f32>(1.0, -1.0);

    // The hand and gun are in front of everything: where they are, the station
    // is not traced at all.
    let found = march_view_model(normalize(
        vec3<f32>(screen.x * frame.camera_position.w, screen.y * frame.camera_right.w, 1.0)));
    if (found.found) {
        return finish(model_light(found));
    }

    let direction = normalize(
        frame.camera_forward.xyz
            + frame.camera_right.xyz * screen.x * frame.camera_position.w
            + frame.camera_up.xyz * screen.y * frame.camera_right.w,
    );
    let origin = frame.camera_position.xyz;

    var hit = trace(origin, direction);
    // A biobot or a glow stick nearer than the station takes its place.
    let seen = trace_creatures(origin, direction, hit.distance);
    var surface: Material;
    if (seen.index >= 0) {
        hit.distance = seen.distance;
        hit.position = seen.position;
        hit.normal = seen.normal;
        surface = creature_material(seen);
        lit_creature = seen.index;
    } else {
        surface = scorched(hit, material(hit));
    }
    let to_eye = -direction;

    // There is no ambient light: what no lamp reaches stays black.
    let lantern = lantern_light(hit.position, hit.normal, surface.normal);
    var light = LANTERN_COLOUR * lantern;
    var shiny = LANTERN_COLOUR * lantern
        * highlight(surface, normalize(frame.lantern_position.xyz - hit.position), to_eye);
    var shine = vec3<f32>(0.0);

    // Every other light is one entry of the list. Each asks for its own
    // shadow ray inside `point_light`.
    for (var i = 0u; i < frame.sizes.w; i++) {
        let lamp = frame.lights[i];
        let amount = point_light(lamp.position.xyz, hit.position, hit.normal, surface.normal);
        light += lamp.colour.rgb * amount;
        shiny += lamp.colour.rgb * amount
            * highlight(surface, normalize(lamp.position.xyz - hit.position), to_eye);
        // Exit lamps and sparks are bright points when seen directly.
        if (lamp.colour.w > 0.0) {
            var radius = select(0.07, 0.09, lamp.position.w < 0.5);
            // The ball of fire of a bursting worm.
            if (lamp.position.w > 8.5) {
                radius = 0.45;
            }
            shine += lamp.colour.rgb * lamp.colour.w
                * glow(lamp.position.xyz, origin, direction, hit.distance, radius);
        }
    }

    var colour = surface.colour * light + shiny * SHINE_GAIN + shine + surface.emission;
    colour += LANTERN_COLOUR * dust_light(origin, direction, hit.distance, pixel.xy);
    colour += particle_light(origin, direction, hit.distance);
    colour += beam_light(origin, direction);
    colour += bolt_light(origin, direction, hit.distance);
    return finish(colour);
}

// What every pixel goes through at the end, the station and the hand alike.
fn finish(light: vec3<f32>) -> vec4<f32> {
    var colour = light;
    if (frame.effects.x >= 0.0) {
        let seconds = frame.effects.x;
        colour += flashes(seconds);
        // Everything fades to black at the end.
        colour *= 1.0 - smoothstep(DESTRUCTION_SECONDS - 1.0, DESTRUCTION_SECONDS, seconds);
    }
    return vec4<f32>(to_screen(colour), 1.0);
}
// end snippet: picture
