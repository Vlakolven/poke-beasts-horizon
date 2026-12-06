// PokeSky Lite — Vibrant cerulean day sky, golden-coral sunrises/sunsets,
// silver moon halo, and soft animated Overworld aurora ribbons (pure ALU, zero textures).
override sun_glow: f32 = 0.75;
override aurora: f32 = 0.65;

fn sky(input: SkyInput) -> vec4<f32> {
    let d = normalize(input.direction);
    let clear = 1.0 - frame.rain * 0.85;
    let day = daylight() * clear;
    let night = nightfall() * clear;
    let low = sun_low();
    let near_horizon = 1.0 - smoothstep(0.0, 0.42, abs(d.y));

    // 1) Crisp cerulean zenith & airy pastel horizon by day
    let zenith = smoothstep(0.08, 0.95, d.y) * day * 0.16;
    var col = input.color.rgb * pow(1.0 - zenith * vec3<f32>(0.52, 0.22, 0.0), vec3<f32>(2.2));
    col += vec3<f32>(0.05, 0.11, 0.18) * near_horizon * day * (1.0 - low * 0.7) * 0.45;

    // 2) Sun corona + rich golden/coral sunrise & sunset horizon scatter
    let toward_sun = max(dot(d, frame.sun_direction), 0.0);
    let sun_disc = pow(toward_sun, 24.0) * 0.45 + pow(toward_sun, 5.0) * 0.55;
    let sunset_band = near_horizon * (0.28 + 0.72 * toward_sun * toward_sun);
    let sunset_tint = mix(vec3<f32>(1.0, 0.24, 0.06), vec3<f32>(0.96, 0.18, 0.34), smoothstep(0.0, 0.35, d.y));
    col += sunset_tint * (sun_disc * 0.55 + sunset_band * 0.45) * low * day * sun_glow;
    col += vec3<f32>(0.95, 0.86, 0.62) * pow(toward_sun, 18.0) * day * (1.0 - low) * sun_glow * 0.22;

    // 3) Nighttime: deep indigo velvet sky + silver moon halo + subtle Northern Aurora!
    if night > 0.001 {
        let toward_moon = max(dot(d, frame.moon_direction), 0.0);
        let moon_halo = pow(toward_moon, 12.0) * 0.16 + pow(toward_moon, 3.0) * 0.04;
        col += vec3<f32>(0.34, 0.48, 0.78) * moon_halo * night;
        // Soft midnight-blue horizon mist
        col += vec3<f32>(0.014, 0.024, 0.052) * near_horizon * night;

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

    return vec4<f32>(max(col, vec3<f32>(0.0)), input.color.a);
}
