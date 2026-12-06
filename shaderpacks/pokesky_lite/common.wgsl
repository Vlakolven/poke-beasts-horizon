// PokeSky Lite v2.2 — Shared helpers (pure ALU, zero textures, Intel UHD friendly).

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

// Reconstruct camera-relative world position from screen UV (0..1) and reversed depth (available in all stages!).
fn screen_to_world(uv: vec2<f32>, depth: f32) -> vec3<f32> {
    let clip = vec4<f32>(uv.x * 2.0 - 1.0, 1.0 - uv.y * 2.0, depth, 1.0);
    let view = frame.projection_inverse * clip;
    let inv_w = 1.0 / select(view.w, 1.0, abs(view.w) < 1e-6);
    return (frame.view_inverse * vec4<f32>(view.xyz * inv_w, 0.0)).xyz;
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
        p = vec2<f32>(p.x * 1.62 - p.y * 1.24, p.x * 1.24 + p.y * 1.62) + vec2<f32>(17.3, 9.1);
        amp *= 0.48;
    }
    return v;
}

// Crisp 3-band Breath of the Wild cel-shading lighting ramp.
fn cel_ramp(x: f32) -> f32 {
    let s1 = smoothstep(0.28, 0.34, x);
    let s2 = smoothstep(0.64, 0.70, x);
    let banded = 0.24 + 0.44 * s1 + 0.46 * s2;
    let base = mix(x, banded, smoothstep(0.05, 0.16, x));
    return base + max(x - 1.14, 0.0);
}

// Smooth anti-aliased cartoon tonal posterization (snaps texture brightness into clean painted Zelda tiers!).
fn cartoon_steps(v: f32, levels: f32) -> f32 {
    let scaled = max(v, 0.0) * levels;
    let lo = floor(scaled);
    let frac = fract(scaled);
    // Sharp yet flicker-free transition between painted bands
    let stepped = lo + smoothstep(0.36, 0.64, frac);
    return stepped / levels;
}

// Cartoonize linear RGB albedo while preserving pure vivid hues (no muddy RGB-channel banding!).
fn cartoonize_albedo(rgb: vec3<f32>, strength: f32) -> vec3<f32> {
    let lin = max(rgb, vec3<f32>(0.0));
    let l_lin = max(luminance(lin), 0.0005);
    let l_gam = pow(l_lin, 1.0 / 2.2);
    let q_gam = cartoon_steps(l_gam, 4.5);
    let q_lin = pow(max(q_gam, 0.001), 2.2);
    var out_c = lin * clamp(q_lin / l_lin, 0.55, 1.45);
    // Lift hue vibrancy slightly for clean Wind Waker / BotW painted look
    let o_lum = luminance(out_c);
    out_c = max(mix(vec3<f32>(o_lum), out_c, 1.18), vec3<f32>(0.0));
    return mix(lin, out_c, strength);
}

// Fast pure-ALU sky + cloud + sun/moon reflection for realistic water & wet ground (0 extra render passes!).
fn eval_sky_reflection(dir_in: vec3<f32>) -> vec3<f32> {
    let d = normalize(vec3<f32>(dir_in.x, max(dir_in.y, 0.02), dir_in.z));
    if frame.dimension != 0 {
        return frame.fog_color * 0.85;
    }
    let clear = 1.0 - frame.rain * 0.82;
    let day_w = daylight() * clear;
    let night_w = nightfall() * clear;
    let low = sun_low();
    let sun_dir = frame.sun_direction / max(length(frame.sun_direction), 0.0001);
    let moon_dir = frame.moon_direction / max(length(frame.moon_direction), 0.0001);

    let zenith_day = vec3<f32>(0.11, 0.36, 0.82);
    let horiz_day = vec3<f32>(0.54, 0.78, 0.98);
    let horiz_set = vec3<f32>(1.18, 0.44, 0.18);
    let zenith_nht = vec3<f32>(0.008, 0.016, 0.048);
    let horiz_nht = vec3<f32>(0.026, 0.046, 0.095);

    let sky_z = mix(zenith_nht, zenith_day, day_w);
    let sky_h = mix(horiz_nht, mix(horiz_day, horiz_set, low * 0.85), day_w);
    var col = mix(sky_h, sky_z, smoothstep(0.0, 0.65, d.y));
    col = mix(col, vec3<f32>(0.16, 0.20, 0.26), frame.rain * 0.72);

    // Lightweight reflected cloud wisps (1 noise lookup!)
    let c_uv = d.xz / (d.y + 0.18) * 0.32 - WIND_DIR * (frame.time * 0.028);
    let cn = smoothstep(0.42, 0.78, noise2(c_uv) * 0.72 + noise2(c_uv * 2.3) * 0.28);
    let c_col = mix(vec3<f32>(0.14, 0.20, 0.32), mix(vec3<f32>(1.05, 1.04, 1.00), vec3<f32>(1.25, 0.60, 0.32), low), day_w);
    col = mix(col, c_col, cn * smoothstep(0.02, 0.22, d.y) * 0.62);

    // Sun & Moon crisp water/puddle reflection path
    let toward_sun = max(dot(d, sun_dir), 0.0);
    let toward_moon = max(dot(d, moon_dir), 0.0);
    let sun_spec = pow(toward_sun, 160.0) * 2.6 + pow(toward_sun, 22.0) * 0.42;
    let moon_spec = pow(toward_moon, 120.0) * 0.95 + pow(toward_moon, 16.0) * 0.14;
    let sun_tint = mix(vec3<f32>(1.10, 0.98, 0.76), vec3<f32>(1.45, 0.62, 0.22), low);
    col += sun_tint * sun_spec * smoothstep(-0.08, 0.08, sun_dir.y) * clear;
    col += vec3<f32>(0.68, 0.80, 1.05) * moon_spec * night_w;

    return max(col, vec3<f32>(0.0));
}
