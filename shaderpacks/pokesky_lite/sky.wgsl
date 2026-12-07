// PokeSky Lite v2.4 — Scenic Atmospheric Sky (Rayleigh/Mie gradients, Milky Way & colored stars,
// luminous circular Sun, cratered phased Moon, painterly sunlit billowing clouds & soft Aurora).
override clouds: f32 = 0.85;
override sun_glow: f32 = 0.80;
override aurora: f32 = 0.65;

fn sky(input: SkyInput) -> vec4<f32> {
    let d = normalize(input.direction);
    if frame.dimension != 0 {
        return input.color;
    }

    let clear = 1.0 - frame.rain * 0.85;
    let sun_dir = frame.sun_direction / max(length(frame.sun_direction), 0.0001);
    let moon_dir = frame.moon_direction / max(length(frame.moon_direction), 0.0001);
    let sun_h = sun_dir.y;
    let day = smoothstep(-0.10, 0.18, sun_h);
    let night = smoothstep(0.08, -0.18, sun_h);
    let twi = (1.0 - smoothstep(0.0, 0.34, abs(sun_h))) * clear;

    let elev = max(d.y, 0.0);
    let horiz = pow(1.0 - clamp(elev, 0.0, 1.0), 3.4);
    let mid_band = pow(1.0 - clamp(elev, 0.0, 1.0), 1.45);
    let above_horizon = smoothstep(-0.03, 0.03, d.y);

    // 1) Cohesive physical-inspired atmospheric sky gradients (no muddy vanilla sky!)
    let day_zenith = vec3<f32>(0.07, 0.25, 0.72);
    let day_mid    = vec3<f32>(0.22, 0.54, 0.92);
    let day_horiz  = vec3<f32>(0.68, 0.86, 0.99);
    var day_sky = mix(day_zenith, day_mid, mid_band);
    day_sky = mix(day_sky, day_horiz, horiz * 0.92);

    let set_zenith = vec3<f32>(0.09, 0.14, 0.38);
    let set_mid    = vec3<f32>(0.42, 0.26, 0.44);
    let set_horiz  = vec3<f32>(1.05, 0.56, 0.34);
    var set_sky = mix(set_zenith, set_mid, mid_band);
    set_sky = mix(set_sky, set_horiz, horiz);

    let nht_zenith = vec3<f32>(0.007, 0.012, 0.036);
    let nht_horiz  = vec3<f32>(0.022, 0.038, 0.082);
    let nht_sky = mix(nht_zenith, nht_horiz, horiz);

    var col = mix(nht_sky, day_sky, day);
    col = mix(col, set_sky, twi * 0.82 * sun_glow);

    // Rain / overcast atmospheric blend
    let rain_sky = mix(vec3<f32>(0.08, 0.10, 0.14), vec3<f32>(0.34, 0.40, 0.48), day);
    col = mix(col, rain_sky, frame.rain * 0.78);

    // Smooth below-horizon ground haze
    let below_col = mix(vec3<f32>(0.015, 0.022, 0.045), mix(day_horiz * 0.65, set_horiz * 0.55, twi), day);
    col = mix(below_col, col, smoothstep(-0.18, 0.02, d.y));

    // 2) Soft Mie forward scattering around the Sun
    let cos_sun = dot(d, sun_dir);
    let toward_sun = max(cos_sun, 0.0);
    let mie_wide = pow(toward_sun, 4.0) * 0.22 + pow(toward_sun, 18.0) * 0.35;
    let mie_col = mix(vec3<f32>(1.0, 0.93, 0.78), vec3<f32>(1.15, 0.62, 0.26), twi);
    col += mie_col * mie_wide * smoothstep(-0.14, 0.10, sun_h) * clear * sun_glow * (0.35 + 0.65 * horiz);

    // 3) Deep night sky: subtle Milky Way band, crisp multi-colored stars & soft Northern Aurora
    if night > 0.001 && clear > 0.05 && d.y > 0.01 {
        let star_fade = night * clear * smoothstep(0.01, 0.22, d.y);

        // Subtle Milky Way diagonal stardust ribbon
        let mw_band = exp(-pow(dot(d, normalize(vec3<f32>(0.55, 0.35, -0.75))) * 3.8, 2.0));
        let mw_noise = fbm3(d.xz / (d.y + 0.45) * 2.2 + vec2<f32>(3.1, 7.4));
        col += vec3<f32>(0.045, 0.062, 0.115) * mw_band * smoothstep(0.32, 0.78, mw_noise) * star_fade;

        // Crisp twinkling stars (2 density layers)
        let sp1 = d * 135.0;
        let sc1 = floor(sp1);
        let sf1 = fract(sp1) - 0.5;
        let sh1 = hash31(sc1);
        if sh1 > 0.980 {
            let core = smoothstep(0.22, 0.03, length(sf1));
            let tw = 0.68 + 0.32 * sin(frame.time * 2.4 + sh1 * 180.0);
            let tint = mix(vec3<f32>(0.76, 0.88, 1.0), vec3<f32>(1.0, 0.90, 0.74), fract(sh1 * 47.3));
            col += tint * core * tw * star_fade * 0.95;
        }

        // Soft animated aurora curtains
        if aurora > 0.001 && d.y > 0.06 {
            let p = d.xz / (d.y + 0.34);
            let t = frame.time * 0.14;
            let w1 = sin(p.x * 2.0 + t + sin(p.y * 1.3 - t * 0.6) * 1.1);
            let w2 = sin(p.x * 3.5 - p.y * 2.1 + t * 1.1);
            let rib = smoothstep(0.38, 0.96, 0.5 + 0.30 * w1 + 0.22 * w2);
            let a_elev = smoothstep(0.06, 0.28, d.y) * (1.0 - smoothstep(0.55, 0.92, d.y));
            let a_col = mix(vec3<f32>(0.08, 0.88, 0.58), vec3<f32>(0.42, 0.28, 0.95), smoothstep(-0.4, 0.6, w2));
            col += a_col * rib * a_elev * star_fade * aurora * 0.14;
        }
    }

    // 4) Radiant circular Sun (anti-aliased disc + soft golden corona)
    let sun_vis = smoothstep(-0.08, 0.06, sun_h) * clear * above_horizon;
    if sun_vis > 0.001 && cos_sun > 0.86 {
        let outer = mix(0.9978, 0.9968, twi);
        let inner = mix(0.9987, 0.9981, twi);
        let disc = smoothstep(outer, inner, cos_sun);
        let corona = pow(toward_sun, 200.0) * 0.52 + pow(toward_sun, 32.0) * 0.14;
        let core_c = mix(vec3<f32>(2.40, 2.25, 1.88), vec3<f32>(2.60, 1.38, 0.52), twi * 0.85);
        let halo_c = mix(vec3<f32>(1.0, 0.92, 0.70), vec3<f32>(1.0, 0.52, 0.20), twi);
        col += halo_c * corona * sun_vis * (0.45 + 0.55 * sun_glow);
        col = mix(col, core_c, disc * sun_vis);
    }

    // 5) Circular Cratered Moon with true lunar phases
    let cos_moon = dot(d, moon_dir);
    let moon_vis = smoothstep(-0.08, 0.06, moon_dir.y) * clear * above_horizon;
    if moon_vis > 0.001 && cos_moon > 0.78 {
        let toward_moon = max(cos_moon, 0.0);
        let halo = pow(toward_moon, 20.0) * 0.15 + pow(toward_moon, 5.0) * 0.03;
        col += vec3<f32>(0.38, 0.54, 0.86) * halo * moon_vis * (0.35 + 0.65 * night);

        let m_ref = select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(1.0, 0.0, 0.0), abs(moon_dir.y) > 0.94);
        let m_right = normalize(cross(m_ref, moon_dir));
        let m_up = cross(moon_dir, m_right);
        let m_xy = vec2<f32>(dot(d, m_right), dot(d, m_up)) / 0.046;
        let m_d2 = dot(m_xy, m_xy);

        if m_d2 < 1.0 && cos_moon > 0.0 {
            let edge = smoothstep(1.0, 0.88, m_d2);
            let mz = sqrt(max(1.0 - m_d2, 0.0));
            let mn = vec3<f32>(m_xy.x, m_xy.y, mz);
            let phase_angle = f32(frame.moon_phase) * 0.7853982;
            let phase_light = normalize(vec3<f32>(-sin(phase_angle), 0.12, cos(phase_angle)));
            let phase_lit = smoothstep(-0.08, 0.22, dot(mn, phase_light));

            let mare = noise2(m_xy * 2.6 + vec2<f32>(4.2, 1.7));
            let craters = noise2(m_xy * 7.4 + vec2<f32>(11.5, 6.3));
            let albedo = (0.70 + 0.24 * smoothstep(0.32, 0.75, mare)) * (0.88 + 0.12 * craters);
            let limb = 0.80 + 0.20 * mz;

            let lit_c = vec3<f32>(1.25, 1.36, 1.58) * albedo * limb;
            let dark_c = vec3<f32>(0.022, 0.032, 0.060) * (0.6 + 0.4 * albedo);
            col = mix(col, mix(dark_c, lit_c, phase_lit), edge * moon_vis);
        }
    }

    // 6) Painterly sunlit billowing clouds (clean sky-tinted undersides, zero muddy smudges!)
    if clouds > 0.001 && d.y > 0.015 {
        let proj = d.xz / (d.y + 0.18);
        let drift = WIND_DIR * (frame.time * 0.022);
        let uv_c = proj * 0.28 - drift;

        // Domain-warped puffs for natural billowing silhouettes
        let warp = vec2<f32>(noise2(uv_c * 1.4 + vec2<f32>(5.2, 1.3)), noise2(uv_c * 1.4 + vec2<f32>(1.7, 9.2))) - 0.5;
        let base_n = fbm3(uv_c + warp * 0.45);
        let puff_n = noise2(uv_c * 3.1 + drift * 0.35);
        let cover = mix(0.50, 0.30, frame.rain);
        let density = base_n * 0.82 + puff_n * 0.18 - cover;
        let c_alpha = smoothstep(0.0, 0.26, density) * clouds;

        let cirrus = smoothstep(0.60, 0.88, noise2(proj * 0.16 - drift * 0.4)) * 0.18 * clear * clouds;
        let h_fade = smoothstep(0.015, 0.24, d.y);
        let total_a = clamp((c_alpha * 0.86 + cirrus) * h_fade, 0.0, 0.92);

        if total_a > 0.002 {
            let light_xz = select(moon_dir.xz, sun_dir.xz, sun_h > -0.05);
            let lit_n = fbm3(uv_c + warp * 0.45 + light_xz * 0.18);
            let shade = clamp(1.0 - max(lit_n - base_n, 0.0) * 2.2, 0.38, 1.0);
            let top_b = clamp(0.50 + 0.50 * shade - c_alpha * 0.16, 0.28, 1.0);

            // Clean bright ivory cloud tops & airy sky-blue undersides!
            let day_lit = vec3<f32>(1.04, 1.04, 1.02);
            let day_shd = vec3<f32>(0.58, 0.72, 0.90);

            let set_lit = vec3<f32>(1.18, 0.72, 0.46);
            let set_shd = vec3<f32>(0.42, 0.32, 0.50);

            let nht_lit = vec3<f32>(0.14, 0.20, 0.32);
            let nht_shd = vec3<f32>(0.04, 0.06, 0.11);

            var c_lit = mix(nht_lit, mix(day_lit, set_lit, twi * sun_glow), day);
            var c_shd = mix(nht_shd, mix(day_shd, set_shd, twi * sun_glow), day);
            c_lit = mix(c_lit, vec3<f32>(0.34, 0.38, 0.44), frame.rain * 0.75);
            c_shd = mix(c_shd, vec3<f32>(0.16, 0.19, 0.25), frame.rain * 0.75);

            var c_col = mix(c_shd, c_lit, top_b);
            let thin = 1.0 - c_alpha * 0.65;
            let silver = pow(toward_sun, 12.0) * thin * smoothstep(-0.08, 0.10, sun_h) * clear;
            c_col += mix(vec3<f32>(1.0, 0.95, 0.82), vec3<f32>(1.20, 0.65, 0.32), twi) * silver * 0.42;

            // Blend distant clouds seamlessly into horizon sky color
            let final_c = mix(col, c_col, total_a * (0.45 + 0.55 * h_fade));
            col = final_c;
        }
    }

    return vec4<f32>(max(col, vec3<f32>(0.0)), input.color.a);
}
