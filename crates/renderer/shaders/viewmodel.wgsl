// The right hand in its suit glove, holding the ray gun. This file is joined
// to the end of `trace.wgsl` when the shader is loaded.
//
// The shapes live in camera space (x right, y up, z ahead, in metres), so the
// hand moves with the view and can never go into a wall. They are signed
// distance functions: each one says how far a point is from its surface, and
// the ray walks forward by that much until it arrives.

// snippet: viewmodel-shapes
const GRIP: vec3<f32> = vec3<f32>(0.208, -0.159, 0.474);
const EMITTER: vec3<f32> = vec3<f32>(0.15, -0.060, 0.64);
const BODY: vec3<f32> = vec3<f32>(0.19, -0.090, 0.50);

const GUNMETAL: u32 = 0u;
const SILVER: u32 = 1u;
const BRASS: u32 = 2u;
const GRIP_DARK: u32 = 3u;
const GLASS: u32 = 4u;
const PILOT: u32 = 5u;
const GLOVE: u32 = 6u;
const CUFF: u32 = 7u;
const SLEEVE: u32 = 8u;

struct Part {
    distance: f32,
    material: u32,
}

fn nearer(a: Part, distance: f32, material: u32) -> Part {
    if (distance < a.distance) {
        return Part(distance, material);
    }
    return a;
}

// A stick with round ends.
fn capsule(p: vec3<f32>, a: vec3<f32>, b: vec3<f32>, radius: f32) -> f32 {
    let along = b - a;
    let h = clamp(dot(p - a, along) / dot(along, along), 0.0, 1.0);
    return length(p - a - along * h) - radius;
}

// A ring around the line through `centre` in the direction `axis`.
fn ring(p: vec3<f32>, centre: vec3<f32>, axis: vec3<f32>, radius: f32, thick: f32) -> f32 {
    let q = p - centre;
    let h = dot(q, axis);
    return length(vec2<f32>(length(q - axis * h) - radius, h)) - thick;
}

// Joins two shapes with a soft crease, as cloth would.
fn soft(a: f32, b: f32, width: f32) -> f32 {
    let h = max(width - abs(a - b), 0.0) / width;
    return min(a, b) - h * h * width * 0.25;
}

// A box with rounded edges, `half` being half of each side.
fn block(p: vec3<f32>, half: vec3<f32>, round: f32) -> f32 {
    let q = abs(p) - half + round;
    return length(max(q, vec3<f32>(0.0))) + min(max(q.x, max(q.y, q.z)), 0.0) - round;
}

// A can with flat ends, lying along z.
fn can(p: vec3<f32>, radius: f32, half: f32) -> f32 {
    let q = vec2<f32>(length(p.xy) - radius, abs(p.z) - half);
    return length(max(q, vec2<f32>(0.0))) + min(max(q.x, q.y), 0.0) - 0.0012;
}

// The same point in gun coordinates: z runs along the barrel, y is the top.
fn gun_space(p: vec3<f32>) -> vec3<f32> {
    let axis = normalize(EMITTER - BODY);
    let top = normalize(vec3<f32>(0.0, 1.0, 0.0) - axis * axis.y);
    let side = cross(top, axis);
    let q = p - BODY;
    return vec3<f32>(dot(q, side), dot(q, top), dot(q, axis));
}

fn ray_gun(p: vec3<f32>) -> Part {
    let g = gun_space(p);
    let muzzle = length(EMITTER - BODY);
    let along = vec3<f32>(0.0, 0.0, 1.0);

    // The main body, its sloped nose and the power cell at the back.
    let nose = dot(g.yz, vec2<f32>(0.80, 0.60)) - 0.045;
    var part = Part(max(block(g - vec3<f32>(0.0, -0.002, -0.006), vec3<f32>(0.021, 0.022, 0.060),
                              0.006), nose), GUNMETAL);
    part = nearer(part, can(g - vec3<f32>(0.0, -0.002, -0.072), 0.016, 0.008), SILVER);
    part = nearer(part, can(g - vec3<f32>(0.0, -0.002, -0.083), 0.009, 0.004), BRASS);
    // The small upper unit, clipped on top, and its sight.
    part = nearer(part, block(g - vec3<f32>(0.0, 0.030, -0.012), vec3<f32>(0.0145, 0.0095, 0.040),
                              0.005), SILVER);
    part = nearer(part, block(g - vec3<f32>(0.0, 0.042, 0.018), vec3<f32>(0.0022, 0.004, 0.006),
                              0.001), GUNMETAL);
    // A thumb wheel to set the power.
    part = nearer(part, can((g - vec3<f32>(0.0, 0.041, -0.036)).zyx, 0.0085, 0.0065), BRASS);
    // The raised plate on the side the player sees, with three small lamps.
    part = nearer(part, block(g - vec3<f32>(-0.0215, -0.003, -0.012), vec3<f32>(0.0022, 0.012, 0.030),
                              0.001), SILVER);
    for (var i = 0; i < 3; i++) {
        let at = vec3<f32>(-0.0236, 0.002, -0.028 + 0.011 * f32(i));
        part = nearer(part, length(g - at) - 0.0029, PILOT);
    }
    // The barrel: a collar, a thin tube with cooling discs and the emitter.
    part = nearer(part, can(g - vec3<f32>(0.0, 0.0, 0.058), 0.0145, 0.009), SILVER);
    part = nearer(part, can(g - vec3<f32>(0.0, 0.0, 0.5 * (muzzle + 0.06)), 0.0062,
                            0.5 * (muzzle - 0.07)), GUNMETAL);
    for (var i = 0; i < 3; i++) {
        let at = vec3<f32>(0.0, 0.0, 0.078 + 0.012 * f32(i));
        part = nearer(part, can(g - at, 0.0108, 0.0012), SILVER);
    }
    part = nearer(part, can(g - vec3<f32>(0.0, 0.0, muzzle - 0.010), 0.0105, 0.005), BRASS);
    part = nearer(part, ring(g, along * (muzzle - 0.003), along, 0.0085, 0.0022), SILVER);
    part = nearer(part, length(g - along * muzzle) - 0.0072, GLASS);
    // A thin pipe from the body to the collar, below the barrel.
    part = nearer(part, capsule(g, vec3<f32>(-0.010, -0.017, 0.040),
                                vec3<f32>(-0.006, -0.011, 0.072), 0.0034), BRASS);

    // The grip, a flat slab leaning back, then the trigger and its guard.
    let down = normalize(vec3<f32>(0.020, -0.065, -0.023));
    let across = normalize(cross(down, vec3<f32>(0.0, 0.0, 1.0)));
    let h = p - vec3<f32>(0.208, -0.160, 0.473);
    let held = vec3<f32>(dot(h, across), dot(h, down), dot(h, cross(across, down)));
    part = nearer(part, block(held, vec3<f32>(0.013, 0.040, 0.019), 0.007), GRIP_DARK);
    part = nearer(part, block(held - vec3<f32>(0.0, 0.043, 0.0), vec3<f32>(0.015, 0.005, 0.021),
                              0.002), SILVER);
    part = nearer(part, capsule(p, vec3<f32>(0.195, -0.130, 0.508),
                                vec3<f32>(0.197, -0.146, 0.505), 0.0035), BRASS);
    part = nearer(part, ring(p, vec3<f32>(0.192, -0.143, 0.513),
                             normalize(vec3<f32>(1.0, 0.25, 0.1)), 0.022, 0.003), GUNMETAL);
    return part;
}

fn glove(p: vec3<f32>) -> Part {
    var hand = capsule(p, vec3<f32>(0.226, -0.163, 0.458), vec3<f32>(0.240, -0.205, 0.432), 0.038);
    // Three fingers wrap around the front of the grip.
    let grip_top = vec3<f32>(0.198, -0.127, 0.485);
    let grip_down = vec3<f32>(0.020, -0.065, -0.023);
    for (var i = 0; i < 3; i++) {
        let at = grip_top + grip_down * (0.32 + 0.31 * f32(i));
        let knuckle = at + vec3<f32>(0.030, 0.0, -0.006);
        let middle = at + vec3<f32>(0.004, -0.002, 0.030);
        let tip = at + vec3<f32>(-0.027, -0.004, 0.004);
        let finger = min(capsule(p, knuckle, middle, 0.0135), capsule(p, middle, tip, 0.0125));
        hand = soft(hand, finger, 0.006);
    }
    // The first finger lies on the trigger, the thumb along the other side.
    let first = capsule(p, vec3<f32>(0.222, -0.124, 0.472), vec3<f32>(0.192, -0.133, 0.512), 0.014);
    hand = soft(hand, first, 0.008);
    let thumb = capsule(p, vec3<f32>(0.226, -0.151, 0.440), vec3<f32>(0.175, -0.115, 0.466), 0.017);
    hand = soft(hand, thumb, 0.012);
    let wrist = capsule(p, vec3<f32>(0.240, -0.205, 0.432), vec3<f32>(0.268, -0.239, 0.404), 0.036);
    hand = soft(hand, wrist, 0.015);

    var part = Part(hand, GLOVE);
    // The locking ring of the pressure suit, then the sleeve.
    let arm_axis = normalize(vec3<f32>(0.62, -0.63, -0.47));
    part = nearer(part, ring(p, vec3<f32>(0.272, -0.243, 0.401), arm_axis, 0.041, 0.010), CUFF);
    part = nearer(part, capsule(p, vec3<f32>(0.292, -0.263, 0.386), vec3<f32>(0.420, -0.387, 0.290),
                                0.050), SLEEVE);
    return part;
}

// Undoes the pose: where this point is on the hand at rest.
fn at_rest(p: vec3<f32>) -> vec3<f32> {
    let q = p - frame.gun_pose.xyz - GRIP;
    let s = sin(frame.gun_pose.w);
    let c = cos(frame.gun_pose.w);
    return GRIP + vec3<f32>(q.x, q.y * c - q.z * s, q.y * s + q.z * c);
}

// The whole model, moved by the pose: kicked back and turned around the grip.
fn view_model(p: vec3<f32>) -> Part {
    let rest = at_rest(p);
    let gun = ray_gun(rest);
    let hand = glove(rest);
    return nearer(gun, hand.distance, hand.material);
}
// end snippet: viewmodel-shapes

// snippet: viewmodel-march
// A box around everything above, whatever the pose. Most pixels miss it and
// cost nothing more.
const MODEL_LOW: vec3<f32> = vec3<f32>(0.08, -0.47, 0.20);
const MODEL_HIGH: vec3<f32> = vec3<f32>(0.50, 0.06, 0.72);
const MODEL_STEPS: i32 = 64;

struct ModelHit {
    found: bool,
    point: vec3<f32>,
    material: u32,
}

fn march_view_model(direction: vec3<f32>) -> ModelHit {
    let miss = ModelHit(false, vec3<f32>(0.0), 0u);
    let span = box_span(vec3<f32>(0.0), direction, MODEL_LOW, MODEL_HIGH);
    if (span.x > span.y) {
        return miss;
    }
    var t = max(span.x, 0.0);
    for (var i = 0; i < MODEL_STEPS; i++) {
        let point = direction * t;
        let part = view_model(point);
        // Close enough: half a pixel at this distance.
        if (part.distance < 0.0005) {
            return ModelHit(true, point, part.material);
        }
        t += part.distance;
        if (t > span.y) {
            break;
        }
    }
    return miss;
}

// Which way the surface faces: how the distance grows around the point.
fn model_normal(p: vec3<f32>) -> vec3<f32> {
    let k = vec2<f32>(1.0, -1.0);
    let e = 0.0006;
    return normalize(
        k.xyy * view_model(p + k.xyy * e).distance
            + k.yyx * view_model(p + k.yyx * e).distance
            + k.yxy * view_model(p + k.yxy * e).distance
            + k.xxx * view_model(p + k.xxx * e).distance);
}
// end snippet: viewmodel-march

// snippet: viewmodel-material
// Years of use on a metal part: grime in blotches, fine scratches along the
// barrel and bright specks where the finish has chipped.
fn worn(g: vec3<f32>, colour: vec3<f32>, normal: vec3<f32>, roughness: f32) -> Material {
    let blotch = 0.65 * value_noise_3d(g * 90.0) + 0.35 * value_noise_3d(g * 260.0);
    let dirt = smoothstep(0.48, 0.72, blotch);
    let scratch = smoothstep(0.74, 0.86, value_noise_3d(g * vec3<f32>(900.0, 900.0, 70.0)));
    let chip = smoothstep(0.86, 0.93, value_noise_3d(g * 260.0 + 31.0));
    let grain = 0.85 + 0.3 * value_noise_3d(g * 1400.0);
    var tone = colour * grain;
    tone = mix(tone, vec3<f32>(0.055, 0.032, 0.018), 0.85 * dirt);
    tone = mix(tone, vec3<f32>(0.55, 0.54, 0.52), max(0.7 * scratch, chip) * (1.0 - dirt));
    return make_material(tone, normal, 0.0, mix(roughness, 0.8, dirt), 1.0 - 0.7 * dirt);
}

// A narrow dark cut across the metal where two plates meet, at `at`.
fn groove(along: f32, at: f32) -> f32 {
    return 1.0 - 0.7 * (1.0 - smoothstep(0.0005, 0.0012, abs(along - at)));
}

fn model_material(point: vec3<f32>, normal: vec3<f32>, material: u32) -> Material {
    // Patterns are fixed to the hand, so they do not swim as it moves.
    let rest = at_rest(point);
    let g = gun_space(rest);
    switch material {
        case GUNMETAL: {
            var metal = worn(g, vec3<f32>(0.13, 0.14, 0.15), normal, 0.35);
            var cuts = groove(g.z, 0.030) * groove(g.z, -0.047) * groove(g.y, -0.012);
            // Cooling slots on the flank, near the front.
            if (g.z > 0.022 && g.z < 0.046 && g.y > -0.008 && g.y < 0.012) {
                cuts *= 1.0 - 0.85 * line(fract(g.z * 160.0) - 0.5, 0.17);
            }
            metal.colour *= cuts;
            return metal;
        }
        case SILVER: {
            var steel = worn(g, vec3<f32>(0.34, 0.35, 0.36), normal, 0.28);
            // Screw heads at the corners of the side plate and the upper unit.
            let screw = length(vec2<f32>(abs(g.z + 0.012) - 0.025, abs(g.y + 0.003) - 0.0085));
            if (g.x < -0.018 && screw < 0.0026) {
                steel.colour *= select(0.35, 1.2, screw < 0.0017 && abs(g.y + 0.003) % 0.0017 > 0.0004);
            }
            steel.colour *= groove(g.z, 0.008) * groove(g.z, -0.030);
            return steel;
        }
        case BRASS: {
            var brass = worn(g, vec3<f32>(0.42, 0.28, 0.09), normal, 0.32);
            // Knurls around the thumb wheel.
            if (g.y > 0.030 && g.z < -0.025) {
                let turn = atan2(g.y - 0.041, g.z + 0.036);
                brass.colour *= 1.0 - 0.6 * line(fract(turn * 2.9) - 0.5, 0.2);
            }
            return brass;
        }
        case GRIP_DARK: {
            // Chequered rubber, polished by the glove here and there.
            let rib = line(fract((rest.y + rest.z) * 190.0) - 0.5, 0.14)
                + line(fract((rest.y - rest.z) * 190.0) - 0.5, 0.14);
            let colour = vec3<f32>(0.045, 0.038, 0.032) * (1.0 - 0.6 * min(rib, 1.0))
                * (0.7 + 0.7 * value_noise_3d(rest * 150.0));
            return make_material(colour, normal, 0.0, 0.65, 0.2);
        }
        case GLASS: {
            var glass = make_material(vec3<f32>(0.10, 0.04, 0.03), normal, 0.0, 0.1, 1.0);
            // The emitter glows while there is a charge, and blazes as it fires.
            glass.emission = RAY_COLOUR * (0.35 * frame.gun_flags.x + 5.0 * frame.gun_flags.y);
            return glass;
        }
        case PILOT: {
            var pilot = make_material(vec3<f32>(0.08, 0.05, 0.02), normal, 0.0, 0.15, 0.6);
            // Amber like the visor; dark once the gun is empty.
            pilot.emission = vec3<f32>(0.75, 0.36, 0.05) * frame.gun_flags.x;
            return pilot;
        }
        case CUFF: { return worn(rest, vec3<f32>(0.12, 0.11, 0.10), normal, 0.4); }
        default: {
            // Thick off-white fabric: a weave, creases, ground in grime and,
            // on the glove, a few stitched seams.
            let weave = value_noise_3d(rest * 600.0);
            let crease = value_noise_3d(rest * vec3<f32>(60.0, 160.0, 60.0));
            let grime = smoothstep(0.42, 0.75,
                0.6 * value_noise_3d(rest * 45.0) + 0.4 * value_noise_3d(rest * 140.0));
            var colour = vec3<f32>(0.46, 0.43, 0.36);
            var seam = 0.0;
            if (material == SLEEVE) {
                colour = vec3<f32>(0.34, 0.35, 0.33);
                seam = line(fract((rest.x - rest.y - rest.z) * 17.0) - 0.5, 0.06);
            } else {
                seam = line(fract((rest.x + rest.y * 0.4 - rest.z) * 15.0) - 0.5, 0.018);
            }
            colour *= (0.8 + 0.35 * weave) * (0.8 + 0.4 * crease) * (1.0 - 0.45 * seam);
            colour = mix(colour, vec3<f32>(0.10, 0.075, 0.05), 0.7 * grime);
            return make_material(colour, normal, 0.0, 0.92, 0.0);
        }
    }
}

// end snippet: viewmodel-material

// snippet: viewmodel-light
fn into_world(local: vec3<f32>) -> vec3<f32> {
    return frame.camera_right.xyz * local.x + frame.camera_up.xyz * local.y
        + frame.camera_forward.xyz * local.z;
}

// The light on one point of the hand or gun.
fn model_light(found: ModelHit) -> vec3<f32> {
    let eye = frame.camera_position.xyz;
    let position = eye + into_world(found.point);
    let normal = into_world(model_normal(found.point));
    let surface = model_material(found.point, normal, found.material);
    let to_eye = normalize(eye - position);

    var light = vec3<f32>(0.0);
    var shiny = vec3<f32>(0.0);
    // The hand is below the beam of the helmet lantern, so it gets the light
    // that spills from the lamp around its edge.
    if (frame.lantern_position.w > 0.5) {
        let towards = normalize(frame.lantern_position.xyz - position);
        let spill = LANTERN_COLOUR * (0.12 + 0.55 * max(dot(normal, towards), 0.0));
        light += spill;
        shiny += spill * highlight(surface, towards, to_eye);
    }
    for (var i = 0u; i < frame.sizes.w; i++) {
        let lamp = frame.lights[i];
        // Shadows are asked from the eye, which is never inside a wall.
        if (blocked(eye, lamp.position.xyz)) {
            continue;
        }
        let to_light = lamp.position.xyz - position;
        let distance_squared = dot(to_light, to_light);
        let towards = to_light / sqrt(distance_squared);
        var amount = (0.2 + 0.8 * max(dot(normal, towards), 0.0)) / max(distance_squared, 0.15);
        // The flash is at the tip of the gun itself.
        if (abs(lamp.position.w - 3.0) < 0.5) {
            amount *= 0.2;
        }
        light += lamp.colour.rgb * amount;
        shiny += lamp.colour.rgb * amount * highlight(surface, towards, to_eye);
    }
    // Polished metal also mirrors the room a little, more at the edges.
    let edge = pow(1.0 - max(dot(normal, to_eye), 0.0), 3.0);
    let mirrored = light * surface.metal * (1.0 - surface.roughness) * edge * 0.6;
    return surface.colour * light + shiny * SHINE_GAIN + mirrored + surface.emission;
}
// end snippet: viewmodel-light
