// PokeSky Lite v2.0 — Circular Sun, Cratered Circular Moon with real lunar phases,
// twinkling stars, realistic sunlit procedural clouds & soft Northern Aurora.
override clouds: f32 = 0.80;
override sun_glow: f32 = 0.80;
override aurora: f32 = 0.65;

fn sky(input: SkyInput) -> vec4<f32> {
    let d = normalize(input.direction);
    if frame.dimension != 0 {
        return input.color;
    }

    let clear = 1.0 - frame.rain * 0.85;
    let day = daylight() * clear;
    let night = nightfall() * clear;
    let low = sun_low();
    let near_horizon = 1.0 - smoothstep(0.0, 0.42, abs(d.y));
    let above_horizon = smoothstep(-0.04, 0.04, d.y);

    let sun_dir = frame.sun_direction / max(length(frame.sun_direction), 0.0001);
    let moon_dir = frame.moon_direction / max(length(frame.moon_direction), 0.0001);

    // 1) Crisp cerulean zenith & airy pastel horizon by day
    let zenith = smoothstep(0.08, 0.95, d.y) * day * 0.18;
    var col = input.color.rgb * pow(1.0 - zenith * vec3<f32>(0.52, 0.22, 0.0), vec3<f32>(2.2));
    col += vec3<f32>(0.045, 0.105, 0.175) * near_horizon * day * (1.0 - low * 0.7) * 0.45;

    // 2) Atmospheric solar scatter & warm golden-coral sunrise / sunset bands
    let cos_sun = dot(d, sun_dir);
    let toward_sun = max(cos_sun, 0.0);
    let sun_scatter = pow(toward_sun, 22.0) * 0.48 + pow(toward_sun, 5.0) * 0.52;
    let sunset_band = near_horizon * (0.28 + 0.72 * toward_sun * toward_sun);
    let sunset_tint = mix(vec3<f32>(1.0, 0.26, 0.06), vec3<f32>(0.96, 0.20, 0.36), smoothstep(0.0, 0.35, d.y));
    col += sunset_tint * (sun_scatter * 0.55 + sunset_band * 0.45) * low * day * sun_glow;
    col += vec3<f32>(0.98, 0.88, 0.64) * pow(toward_sun, 16.0) * day * (1.0 - low) * sun_glow * 0.24;

    // 3) Deep night sky, procedural twinkling stars & subtle Northern Aurora (behind moon & clouds!)
    if night > 0.001 {
        col += vec3<f32>(0.012, 0.022, 0.048) * near_horizon * night;

        if d.y > 0.02 {
            // Crisp twinkling stars
            let sp = d * 125.0;
            let scell = floor(sp);
            let sf = fract(sp) - 0.5;
            let sh = hash31(scell);
            if sh > 0.982 {
                let star_dist = length(sf);
                let star_core = smoothstep(0.24, 0.04, star_dist);
                let twinkle = 0.65 + 0.35 * sin(frame.time * 2.6 + sh * 140.0);
                let star_tint = mix(vec3<f32>(0.78, 0.88, 1.0), vec3<f32>(1.0, 0.92, 0.76), fract(sh * 53.7));
                col += star_tint * star_core * twinkle * night * smoothstep(0.02, 0.20, d.y) * 0.85;
            }

            // Soft animated aurora ribbons
            if aurora > 0.001 && d.y > 0.06 {
                let p = d.xz / (d.y + 0.32);
                let t = frame.time * 0.16;
                let wave1 = sin(p.x * 2.1 + t + sin(p.y * 1.4 - t * 0.7) * 1.2);
                let wave2 = sin(p.x * 3.7 - p.y * 2.3 + t * 1.3);
                let ribbon = smoothstep(0.35, 0.96, 0.5 + 0.32 * wave1 + 0.22 * wave2);
                let elev = smoothstep(0.06, 0.28, d.y) * (1.0 - smoothstep(0.55, 0.95, d.y));
                let aur_col = mix(vec3<f32>(0.06, 0.85, 0.54), vec3<f32>(0.42, 0.24, 0.96), smoothstep(-0.4, 0.6, wave2));
                col += aur_col * ribbon * elev * night * aurora * 0.16;
            }
        }
    }

    // 4) Circular Radiant Sun (smooth anti-aliased disc + golden corona)
    let sun_vis = smoothstep(-0.10, 0.06, sun_dir.y) * clear * above_horizon;
    if sun_vis > 0.001 && cos_sun > 0.85 {
        // Slightly larger majestic disc near horizon
        let sun_edge_outer = mix(0.9974, 0.9964, low);
        let sun_edge_inner = mix(0.9985, 0.9979, low);
        let sun_disc = smoothstep(sun_edge_outer, sun_edge_inner, cos_sun);
        let sun_corona = pow(toward_sun, 180.0) * 0.55 + pow(toward_sun, 36.0) * 0.16;
        let core_col = mix(vec3<f32>(2.90, 2.55, 1.95), vec3<f32>(3.10, 1.42, 0.42), low * 0.85);
        let halo_col = mix(vec3<f32>(1.0, 0.86, 0.58), vec3<f32>(1.0, 0.45, 0.14), low);
        col += halo_col * sun_corona * sun_vis * (0.45 + 0.55 * sun_glow);
        col = mix(col, core_col, sun_disc * sun_vis);
    }

    // 5) Circular Cratered Moon with true lunar phases (`frame.moon_phase`)
    let cos_moon = dot(d, moon_dir);
    let moon_vis = smoothstep(-0.10, 0.06, moon_dir.y) * clear * above_horizon;
    if moon_vis > 0.001 && cos_moon > 0.75 {
        let toward_moon = max(cos_moon, 0.0);
        // Silver-indigo atmospheric lunar halo
        let moon_halo = pow(toward_moon, 16.0) * 0.16 + pow(toward_moon, 4.0) * 0.035;
        col += vec3<f32>(0.36, 0.50, 0.82) * moon_halo * moon_vis * (0.35 + 0.65 * night);

        // Build orthonormal tangent basis around moon_dir
        let m_ref = select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(1.0, 0.0, 0.0), abs(moon_dir.y) > 0.94);
        let m_right = normalize(cross(m_ref, moon_dir));
        let m_up = cross(moon_dir, m_right);
        let m_radius = 0.048;
        let m_xy = vec2<f32>(dot(d, m_right), dot(d, m_up)) / m_radius;
        let m_d2 = dot(m_xy, m_xy);

        if m_d2 < 1.0 && cos_moon > 0.0 {
            let edge = smoothstep(1.0, 0.88, m_d2);
            let mz = sqrt(max(1.0 - m_d2, 0.0));
            let mn = vec3<f32>(m_xy.x, m_xy.y, mz);

            // Real phase illumination: 0=full, 2=third quarter, 4=new, 6=first quarter
            let phase_angle = f32(frame.moon_phase) * 0.7853982;
            let phase_light = normalize(vec3<f32>(-sin(phase_angle), 0.12, cos(phase_angle)));
            let phase_lit = smoothstep(-0.10, 0.22, dot(mn, phase_light));

            // Procedural lunar seas (maria) and craters
            let mare = noise2(m_xy * 2.6 + vec2<f32>(4.2, 1.7));
            let craters = noise2(m_xy * 7.4 + vec2<f32>(11.5, 6.3));
            let albedo = (0.68 + 0.26 * smoothstep(0.32, 0.75, mare)) * (0.86 + 0.14 * craters);
            let limb = 0.78 + 0.22 * mz;

            // Lit silver face + faint dark-side earthshine (and hides stars behind dark side!)
            let lit_col = vec3<f32>(1.30, 1.42, 1.68) * albedo * limb;
            let dark_col = vec3<f32>(0.025, 0.036, 0.068) * (0.6 + 0.4 * albedo);
            let moon_surface = mix(dark_col, lit_col, phase_lit);
            col = mix(col, moon_surface, edge * moon_vis);
        }
    }

    // 6) Realistic multi-layered volumetric-style sunlit procedural clouds
    if clouds > 0.001 && d.y > 0.012 {
        // Gentle curved dome projection so horizon clouds recede smoothly into haze
        let proj = d.xz / (d.y + 0.14);
        let drift = WIND_DIR * (frame.time * 0.028);
        let uv_c = proj * 0.34 - drift;

        // Main cumulus deck (3-octave FBM) + wispy upper cirrus veil
        let base_n = fbm3(uv_c);
        let detail_n = noise2(uv_c * 2.7 + drift * 0.6);
        let cover_bias = mix(0.46, 0.28, frame.rain);
        let raw_density = base_n * 0.80 + detail_n * 0.20 - cover_bias;
        let cloud_alpha = smoothstep(0.0, 0.32, raw_density) * clouds;

        let cirrus = smoothstep(0.56, 0.86, noise2(proj * 0.18 - drift * 0.45)) * 0.24 * clear * clouds;
        let horizon_fade = smoothstep(0.012, 0.22, d.y);
        let total_alpha = clamp((cloud_alpha * 0.88 + cirrus) * horizon_fade, 0.0, 0.94);

        if total_alpha > 0.002 {
            // Directional 3D self-shadowing: sample density slightly toward the active sky light
            let light_xz = select(moon_dir.xz, sun_dir.xz, sun_dir.y > -0.05);
            let sun_step = light_xz * 0.22;
            let lit_n = fbm3(uv_c + sun_step);
            let self_shade = clamp(1.0 - max(lit_n - base_n, 0.0) * 2.6, 0.28, 1.0);
            let top_bright = clamp(0.45 + 0.55 * self_shade - cloud_alpha * 0.22, 0.22, 1.0);

            // Time-of-day cloud palette: crisp day white, warm sunset coral/gold, moonlit night, rainy slate
            let day_lit = vec3<f32>(1.05, 1.04, 1.02);
            let day_shd = vec3<f32>(0.42, 0.52, 0.68);

            let set_lit = vec3<f32>(1.28, 0.62, 0.34);
            let set_shd = vec3<f32>(0.32, 0.20, 0.36);

            let nht_lit = vec3<f32>(0.16, 0.22, 0.34);
            let nht_shd = vec3<f32>(0.035, 0.048, 0.085);

            var c_lit = mix(nht_lit, mix(day_lit, set_lit, low * sun_glow), smoothstep(-0.14, 0.16, sun_dir.y));
            var c_shd = mix(nht_shd, mix(day_shd, set_shd, low * sun_glow), smoothstep(-0.14, 0.16, sun_dir.y));

            // Rain & storm darkening
            c_lit = mix(c_lit, vec3<f32>(0.24, 0.27, 0.33), frame.rain * 0.78);
            c_shd = mix(c_shd, vec3<f32>(0.08, 0.10, 0.14), frame.rain * 0.80);

            var cloud_col = mix(c_shd, c_lit, top_bright);

            // Silver-lining rim when sun or moon shines behind thin cloud edges
            let thin_edge = (1.0 - cloud_alpha * 0.65);
            let sun_silver = pow(toward_sun, 10.0) * thin_edge * smoothstep(-0.10, 0.10, sun_dir.y) * clear;
            let moon_silver = pow(max(cos_moon, 0.0), 12.0) * thin_edge * night;
            cloud_col += mix(vec3<f32>(1.0, 0.90, 0.72), vec3<f32>(1.25, 0.56, 0.22), low) * sun_silver * 0.55;
            cloud_col += vec3<f32>(0.42, 0.58, 0.90) * moon_silver * 0.24;

            // Blend smoothly into atmospheric sky haze near horizon
            let dist_haze = mix(cloud_col, input.color.rgb, (1.0 - horizon_fade) * 0.55);
            col = mix(col, dist_haze, total_alpha);
        }
    }

    return vec4<f32>(max(col, vec3<f32>(0.0)), input.color.a);
}
