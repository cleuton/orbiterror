// ---- Biobots, glow sticks and bolts ----------------------------------------
//
// Worms and blobs are signed distance shapes made around the very spheres a
// shot is tested against, marched only inside a ball that holds each one.

struct Bot {
    bound: vec4<f32>,            // centre, radius
    info: vec4<f32>,             // kind (0 worm, 1 blob), glow, charge, dead
    up: vec4<f32>,               // away from its surface; w: parts used
    parts: array<vec4<f32>, 7>,  // centre, radius
}

struct Stick {
    a: vec4<f32>,                // one end; w: light
    b: vec4<f32>,
}

struct Bolt {
    points: array<vec4<f32>, 8>, // w: strength
}

struct Creatures {
    counts: vec4<u32>,           // biobots, sticks, bolts
    bots: array<Bot, 16>,
    sticks: array<Stick, 7>,
    bolts: array<Bolt, 4>,
}

@group(0) @binding(5) var<storage, read> creatures: Creatures;

const CREATURE_STEPS: i32 = 32;
const STICK_RADIUS: f32 = 0.018;
const LIME: vec3<f32> = vec3<f32>(0.28, 0.80, 0.08);
const STICK_GLOW: vec3<f32> = vec3<f32>(0.45, 0.95, 1.0);

// Which creature is being lit, so that it does not shadow itself.
var<private> lit_creature: i32 = -1;

// Where a ray is inside a ball: from x to y, nothing when y is negative.
fn ball_span(origin: vec3<f32>, direction: vec3<f32>, ball: vec4<f32>) -> vec2<f32> {
    let to = ball.xyz - origin;
    let along = dot(to, direction);
    let half = ball.w * ball.w - (dot(to, to) - along * along);
    if (half < 0.0) {
        return vec2<f32>(1.0, -1.0);
    }
    return vec2<f32>(along - sqrt(half), along + sqrt(half));
}

// Two shapes joined with a soft neck of width `k`.
fn soft_union(a: f32, b: f32, k: f32) -> f32 {
    let h = clamp(0.5 + 0.5 * (b - a) / k, 0.0, 1.0);
    return mix(b, a, h) - k * h * (1.0 - h);
}

// snippet: worm-shape
// A head, six segments, and two little legs under each segment.
fn worm_shape(i: u32, p: vec3<f32>) -> f32 {
    let up = creatures.bots[i].up.xyz;
    var before = creatures.bots[i].parts[0];
    var shape = length(p - before.xyz) - before.w;
    var legs = 1e9;
    for (var s = 1; s < 7; s++) {
        let part = creatures.bots[i].parts[s];
        shape = soft_union(shape, length(p - part.xyz) - part.w, 0.025);
        let ahead = normalize(before.xyz - part.xyz + vec3<f32>(1e-5, 0.0, 0.0));
        let side = normalize(cross(up, ahead) + vec3<f32>(0.0, 1e-5, 0.0));
        // The feet swing with the way walked, one segment after the other.
        let walked = dot(part.xyz, vec3<f32>(1.0, 1.0, 1.0)) * 22.0 + f32(s) * 2.1;
        for (var way = -1.0; way < 2.0; way += 2.0) {
            let foot = part.xyz + side * way * 0.105 - up * 0.052
                + ahead * 0.03 * sin(walked + way);
            let knee = part.xyz + side * way * 0.075 + up * 0.005;
            legs = min(legs, capsule(p, part.xyz, knee, 0.012));
            legs = min(legs, capsule(p, knee, foot, 0.008));
        }
        before = part;
    }
    return min(shape, legs);
}
// end snippet: worm-shape

// snippet: blob-shape
// A lumpy ball folded like a brain: grooves where a 3D noise passes its
// middle value.
fn blob_folds(local: vec3<f32>) -> f32 {
    let n = value_noise_3d(local * 34.0 + 11.0);
    return 1.0 - smoothstep(0.0, 0.11, abs(n - 0.5));
}

fn blob_shape(i: u32, p: vec3<f32>) -> f32 {
    let part = creatures.bots[i].parts[0];
    let local = p - part.xyz;
    let lumps = value_noise_3d(local * 16.0) - 0.5;
    return length(local) - part.w * 1.04 - 0.022 * lumps + 0.014 * blob_folds(local);
}
// end snippet: blob-shape

fn creature_shape(i: u32, p: vec3<f32>) -> f32 {
    if (creatures.bots[i].info.x < 0.5) {
        return worm_shape(i, p);
    }
    return blob_shape(i, p);
}

struct Seen {
    distance: f32,
    // The biobot, or 16 plus the stick; -1 for nothing.
    index: i32,
    position: vec3<f32>,
    normal: vec3<f32>,
}

// snippet: creature-trace
// The nearest biobot or glow stick before `limit`.
fn trace_creatures(origin: vec3<f32>, direction: vec3<f32>, limit: f32) -> Seen {
    var seen = Seen(limit, -1, vec3<f32>(0.0), vec3<f32>(0.0, 1.0, 0.0));
    for (var i = 0u; i < creatures.counts.x; i++) {
        let span = ball_span(origin, direction, creatures.bots[i].bound);
        if (span.y < 0.0 || span.x > span.y || span.x > seen.distance) {
            continue;
        }
        // The lumpy blob needs shorter steps than the smooth worm.
        let stride = select(0.9, 0.7, creatures.bots[i].info.x > 0.5);
        var t = max(span.x, 0.02);
        for (var step = 0; step < CREATURE_STEPS; step++) {
            if (t > min(span.y, seen.distance)) {
                break;
            }
            let away = creature_shape(i, origin + direction * t);
            // Far things need less care: a pixel is wider there.
            if (away < 0.0006 * (1.0 + t)) {
                seen.distance = t;
                seen.index = i32(i);
                break;
            }
            t += away * stride;
        }
    }
    for (var i = 0u; i < creatures.counts.y; i++) {
        let stick = creatures.sticks[i];
        let near = pass_by(origin, direction, stick.a.xyz, stick.b.xyz);
        // Wider far away, or it would fall between the pixels.
        let radius = max(STICK_RADIUS, near.y * 0.0022);
        if (near.x < radius && near.y > 0.0 && near.y < seen.distance) {
            seen.distance = near.y - sqrt(radius * radius - near.x * near.x);
            seen.index = 16 + i32(i);
        }
    }
    if (seen.index < 0) {
        return seen;
    }
    seen.position = origin + direction * seen.distance;
    if (seen.index < 16) {
        // The slope of the distance field gives the normal.
        let i = u32(seen.index);
        let e = vec2<f32>(1.0, -1.0) * 0.0015;
        seen.normal = normalize(
            e.xyy * creature_shape(i, seen.position + e.xyy)
            + e.yyx * creature_shape(i, seen.position + e.yyx)
            + e.yxy * creature_shape(i, seen.position + e.yxy)
            + e.xxx * creature_shape(i, seen.position + e.xxx));
    } else {
        let stick = creatures.sticks[seen.index - 16];
        let axis = normalize(stick.b.xyz - stick.a.xyz);
        let off_end = seen.position - stick.a.xyz;
        seen.normal = normalize(off_end - axis * dot(off_end, axis) + vec3<f32>(0.0, 1e-4, 0.0));
    }
    return seen;
}
// end snippet: creature-trace

// snippet: worm-material
// Snake skin: rows of overlapping scales, pale grey-green. No eyes.
fn worm_skin(i: u32, seen: Seen) -> Material {
    var nearest = 0;
    var best = 1e9;
    for (var s = 0; s < 7; s++) {
        let part = creatures.bots[i].parts[s];
        let d = length(seen.position - part.xyz) - part.w;
        if (d < best) {
            best = d;
            nearest = s;
        }
    }
    let centre = creatures.bots[i].parts[nearest].xyz;
    let local = seen.position - centre;
    // Scales: a grid of angles around the segment, each row shifted by half.
    let round = atan2(local.y, local.x) * 5.0;
    let along = local.z * 75.0 + atan2(local.x, local.z) * 4.0;
    let row = floor(along);
    let cell = vec2<f32>(fract(round + 0.5 * row) - 0.5, fract(along) - 0.5);
    let edge = smoothstep(0.28, 0.5, max(abs(cell.x), abs(cell.y)));
    let tone = 0.85 + 0.3 * hash3(vec3<i32>(i32(floor(round + 0.5 * row)), i32(row), nearest));
    var colour = vec3<f32>(0.30, 0.36, 0.26) * tone * (1.0 - 0.55 * edge);
    // Legs are darker than the body.
    if (best > 0.006) {
        colour = vec3<f32>(0.12, 0.13, 0.09);
    }
    var skin = make_material(colour, seen.normal, 0.0, 0.3, 0.45);
    // A faint glow, on the head only, and between its scales.
    if (nearest == 0) {
        skin.emission = LIME * (0.07 + 0.16 * edge) * creatures.bots[i].info.y;
    } else {
        skin.emission = LIME * 0.012 * creatures.bots[i].info.y;
    }
    return skin;
}
// end snippet: worm-material

// snippet: blob-material
// Wet, folded and glowing from inside; much brighter while it warns.
fn blob_skin(i: u32, seen: Seen) -> Material {
    let local = seen.position - creatures.bots[i].parts[0].xyz;
    let groove = blob_folds(local);
    let colour = mix(vec3<f32>(0.28, 0.37, 0.15), vec3<f32>(0.07, 0.11, 0.03), groove);
    var skin = make_material(colour, seen.normal, 0.0, 0.25, 0.35);
    let charge = creatures.bots[i].info.z;
    let inside = mix(0.10, 0.34, groove);
    skin.emission = LIME * creatures.bots[i].info.y * (inside + 3.2 * charge);
    return skin;
}
// end snippet: blob-material

// snippet: stick-shape
// A glow stick is a short tube: `trace_creatures` finds it as a line with a
// radius, and it shines while it is lit and is plain plastic after.
fn stick_material(seen: Seen) -> Material {
    let light = creatures.sticks[seen.index - 16].a.w;
    var tube = make_material(vec3<f32>(0.10, 0.13, 0.14), seen.normal, 0.0, 0.2, 0.3);
    tube.emission = STICK_GLOW * light * 3.0;
    return tube;
}
// end snippet: stick-shape

fn creature_material(seen: Seen) -> Material {
    if (seen.index >= 16) {
        return stick_material(seen);
    }
    let i = u32(seen.index);
    var skin: Material;
    if (creatures.bots[i].info.x < 0.5) {
        skin = worm_skin(i, seen);
    } else {
        skin = blob_skin(i, seen);
    }
    // A glow from inside is strongest where the surface faces the eye, which
    // keeps the shape readable in the dark.
    let to_eye = normalize(frame.camera_position.xyz - seen.position);
    skin.emission *= 0.35 + 0.9 * max(dot(seen.normal, to_eye), 0.0);
    if (creatures.bots[i].info.w > 0.5) {
        skin.colour *= 0.55;
    }
    return skin;
}

// snippet: creature-shadow
// Is a biobot between two points? Asked with the spheres alone, which is much
// cheaper than marching, and a shadow does not need the folds or the legs.
fn creature_between(from_point: vec3<f32>, to_point: vec3<f32>) -> bool {
    let segment = to_point - from_point;
    let span = length(segment);
    let direction = segment / max(span, 1e-5);
    for (var i = 0u; i < creatures.counts.x; i++) {
        if (i32(i) == lit_creature) {
            continue;
        }
        let around = ball_span(from_point, direction, creatures.bots[i].bound);
        if (around.y < 0.0 || around.x > around.y || around.x > span) {
            continue;
        }
        let parts = u32(creatures.bots[i].up.w);
        for (var s = 0u; s < parts; s++) {
            let part = creatures.bots[i].parts[s];
            // A lamp inside a body is that body's own light.
            if (length(to_point - part.xyz) < part.w * 1.5) {
                continue;
            }
            let inside = ball_span(from_point, direction, part);
            if (inside.x < inside.y && inside.x > 0.0 && inside.x < span) {
                return true;
            }
        }
    }
    return false;
}
// end snippet: creature-shadow

// snippet: bolt-shader
// The bolts: a white thread inside a lime glow, from corner to corner.
fn bolt_light(origin: vec3<f32>, direction: vec3<f32>, limit: f32) -> vec3<f32> {
    var sum = vec3<f32>(0.0);
    for (var b = 0u; b < creatures.counts.z; b++) {
        var nearest = vec2<f32>(1e9, 0.0);
        for (var i = 0; i < 7; i++) {
            let near = pass_by(origin, direction, creatures.bolts[b].points[i].xyz,
                               creatures.bolts[b].points[i + 1].xyz);
            if (near.y > 0.0 && near.y < limit && near.x < nearest.x) {
                nearest = near;
            }
        }
        let width = 0.008 + nearest.y * 0.0014;
        let core = 1.0 - smoothstep(0.0, width, nearest.x);
        let halo = exp(-nearest.x * nearest.x / (width * width * 12.0));
        let strength = creatures.bolts[b].points[0].w;
        sum += (vec3<f32>(4.0, 5.0, 3.5) * core + LIME * halo * 2.0) * strength;
    }
    return sum;
}
// end snippet: bolt-shader
