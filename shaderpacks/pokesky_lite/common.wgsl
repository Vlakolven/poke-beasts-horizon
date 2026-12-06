// PokeSky Lite v2.0 — Shared helpers (pure ALU, zero textures, Intel UHD friendly).

// Cohesive horizontal breeze direction shared across clouds, swaying foliage and 3D wind ribbons.
const WIND_DIR = vec2<f32>(0.852803, 0.522233);
const WIND_SIDE = vec2<f32>(-0.522233, 0.852803);

fn luminance(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

// 1 while the sun is above the horizon in the Overworld.
fn daylight() -> f32 {
    return select(0.0, smoothstep(-0.12, 0.14, frame.sun_direction.y), frame.dimension == 0);
}

// 1 at deep night in the Overworld.
fn nightfall() -> f32 {
    return select(0.0, smoothstep(0.08, -0.18, frame.sun_direction.y), frame.dimension == 0);
}

// 1 when the sun sits near the horizon (sunrise / sunset).
fn sun_low() -> f32 {
    return 1.0 - smoothstep(0.0, 0.38, abs(frame.sun_direction.y));
}

// Sine-free hashes: zero precision banding across Intel / AMD / NVIDIA drivers.
fn hash21(p: vec2<f32>) -> f32 {
    var p3 = fract(vec3<f32>(p.x, p.y, p.x) * 0.1031);
    p3 += dot(p3, p3.yzx + 33.33);
    return fract((p3.x + p3.y) * p3.z);
}

fn hash31(p: vec3<f32>) -> f32 {
    var p3 = fract(p * 0.1031);
    p3 += dot(p3, p3.zyx + 31.32);
    return fract((p3.x + p3.y) * p3.z);
}

fn hash33(p: vec3<f32>) -> vec3<f32> {
    var p3 = fract(p * vec3<f32>(0.1031, 0.1030, 0.0973));
    p3 += dot(p3, p3.yxz + 33.33);
    return fract((p3.xxy + p3.yxx) * p3.zyx);
}

// Fast 2D smooth value noise.
fn noise2(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let u = f * f * (3.0 - 2.0 * f);
    let a = hash21(i);
    let b = hash21(i + vec2<f32>(1.0, 0.0));
    let c = hash21(i + vec2<f32>(0.0, 1.0));
    let d = hash21(i + vec2<f32>(1.0, 1.0));
    return mix(mix(a, b, u.x), mix(c, d, u.x), u.y);
}

// 3-octave rotated FBM for soft organic clouds (lightweight for Intel UHD).
fn fbm3(p_in: vec2<f32>) -> f32 {
    var p = p_in;
    var v = 0.0;
    var amp = 0.54;
    for (var i = 0; i < 3; i++) {
        v += amp * noise2(p);
        // Rotate & scale each octave so clouds never form visible grid lines.
        p = vec2<f32>(p.x * 1.62 - p.y * 1.24, p.x * 1.24 + p.y * 1.62) + vec2<f32>(17.3, 9.1);
        amp *= 0.48;
    }
    return v;
}

// Silky 4-tier anime cel-shading lighting ramp (operates on gamma brightness 0..1+).
fn cel_ramp(x: f32) -> f32 {
    let s1 = smoothstep(0.16, 0.25, x);
    let s2 = smoothstep(0.42, 0.53, x);
    let s3 = smoothstep(0.72, 0.84, x);
    let banded = 0.08 + 0.24 * s1 + 0.32 * s2 + 0.36 * s3;
    let base = mix(x, banded, smoothstep(0.03, 0.14, x));
    return base + max(x - 1.0, 0.0);
}
