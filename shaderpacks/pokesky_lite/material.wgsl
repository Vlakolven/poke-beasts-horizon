// PokeSky Lite v2.1 — True Breath of the Wild Cel-Shading on terrain, warm lights & stylized water.
// Uses ONLY `lit_tint` (never reads `tint`/`shade`/`ao`/`face`), keeping terrain RAM at 0% overhead!
override cel_shading: f32 = 0.85;
override warm_lights: f32 = 0.55;
override water_shimmer: f32 = 0.70;

fn material(input: MaterialInput) -> Surface {
    let is_foliage = input.material >= 1u && input.material <= 3u;
    if !input.translucent {
        set_surface(input.normal, 0.0, select(0.0, 1.0, is_foliage));
    }

    let block_l = input.light.x;
    let sky_l = input.light.y;
    let light_dir = frame.light_direction / max(length(frame.light_direction), 0.0001);
    let view_dir = -input.position / max(length(input.position), 0.001);
    let day_w = daylight();
    let clear = 1.0 - frame.rain * 0.55;

    // 1) Breath of the Wild 3-band painted cel-shading (warm sun planes vs cool cobalt shadows!)
    var lit = input.lit_tint;
    var col = input.albedo.rgb * lit;
    if cel_shading > 0.001 && input.fluid == 0u && input.emission < 0.5 {
        let l_lin = max(luminance(lit), 0.0001);
        let l_gam = pow(l_lin, 1.0 / 2.2);

        // Combine face sun-angle + canopy/overhang sky-light drop + vanilla AO into crisp cel tiers
        let ndotl = dot(input.normal, light_dir);
        let sky_open = smoothstep(0.58, 0.94, sky_l);
        let dir_bias = select(ndotl * 0.30, 0.10 + ndotl * 0.14, is_foliage) * sky_l * clear;
        let cel_signal = clamp(l_gam * (0.72 + 0.28 * sky_open) + dir_bias, 0.0, 1.25);

        let cel_gam = cel_ramp(cel_signal);
        let cel_lin = pow(max(cel_gam, 0.0), 2.2);
        let ratio = clamp(cel_lin / l_lin, 0.34, 1.75);
        var cel_lit = lit * ratio;

        // Signature BotW cool-cobalt shadows vs warm creamy Hyrule sunlit planes
        let in_shadow = smoothstep(0.68, 0.36, cel_gam) * sky_l * (1.0 - block_l * 0.85);
        let in_sun = smoothstep(0.76, 1.02, cel_gam) * sky_l * clear;
        let shadow_col = mix(vec3<f32>(0.68, 0.78, 1.18), vec3<f32>(0.62, 0.78, 1.26), day_w);
        let sun_col = mix(vec3<f32>(0.88, 0.94, 1.08), vec3<f32>(1.12, 1.05, 0.90), day_w);

        cel_lit *= mix(vec3<f32>(1.0), shadow_col, in_shadow * 0.68);
        cel_lit *= mix(vec3<f32>(1.0), sun_col, in_sun * 0.55);

        // Lush sunlit Hyrule meadow warmth on grass & tree leaves
        if is_foliage {
            let grass_pop = mix(vec3<f32>(0.82, 1.04, 1.06), vec3<f32>(1.10, 1.09, 0.84), in_sun);
            cel_lit *= mix(vec3<f32>(1.0), grass_pop, day_w * 0.42);
        }

        // Subtle crisp BotW sunlit Fresnel rim along block & hill silhouettes
        let fresnel = 1.0 - abs(dot(view_dir, input.normal));
        let rim = smoothstep(0.62, 0.74, fresnel) * smoothstep(-0.10, 0.35, ndotl) * sky_l * clear;
        let rim_tint = mix(vec3<f32>(0.45, 0.65, 1.0), vec3<f32>(1.0, 0.94, 0.76), day_w);

        // Gentle painterly tonal compression on albedo so block planes read cleanly like hand-painted cel art
        let a_lum = max(luminance(input.albedo.rgb), 0.001);
        let painted_albedo = mix(input.albedo.rgb, input.albedo.rgb * (0.86 + 0.16 * smoothstep(0.08, 0.65, a_lum)), 0.35);
        var cel_col = painted_albedo * cel_lit + painted_albedo * rim_tint * rim * 0.22;
        col = mix(col, cel_col, cel_shading);
    }

    // 2) Warm cozy torch / lantern / campfire block lighting & glowing emissive blocks
    if warm_lights > 0.001 {
        let torch = pow(block_l, 1.45) * warm_lights;
        let warm_tint = mix(vec3<f32>(1.0), vec3<f32>(1.20, 0.98, 0.74), torch * 0.85);
        col *= warm_tint;
        col += input.albedo.rgb * vec3<f32>(0.18, 0.09, 0.025) * torch * block_l;

        if input.emission > 0.05 {
            let em = input.emission * warm_lights;
            col += input.albedo.rgb * vec3<f32>(1.10, 0.92, 0.72) * (em * 0.36);
        }
    }

    // 3) Serene cool-silver moonlight fill outdoors at night (keeps night battles crisp!)
    let night = nightfall();
    if night > 0.01 && sky_l > 0.05 {
        let moon_fill = sky_l * sky_l * night * (1.0 - block_l * 0.75);
        col += input.albedo.rgb * vec3<f32>(0.028, 0.044, 0.088) * moon_fill;
    }

    // 4) Stylized BotW turquoise water with hard-stepped anime sparkle glints
    if input.fluid == 1u && water_shimmer > 0.001 {
        let world_p = input.position + frame.camera_position;
        let t = frame.time * 1.45;
        let r1 = sin(world_p.x * 2.5 + world_p.z * 1.7 + t);
        let r2 = sin(world_p.z * 3.0 - world_p.x * 1.8 - t * 0.85);
        let ripple = normalize(vec3<f32>(r1 * 0.085, 1.0, r2 * 0.085));
        let half_raw = view_dir + light_dir;
        let half_v = half_raw / max(length(half_raw), 0.001);
        let spec_raw = pow(max(dot(ripple, half_v), 0.0), 34.0);
        // Hard-stepped Wind Waker / BotW water sparkle + soft cel wave bands
        let cel_spec = smoothstep(0.16, 0.24, spec_raw) * 1.05;
        let spec = mix(spec_raw, cel_spec, cel_shading * 0.85);
        let fresnel = smoothstep(0.35, 0.78, 1.0 - max(dot(view_dir, input.normal), 0.0));

        let spec_col = mix(vec3<f32>(0.58, 0.78, 1.0), vec3<f32>(1.05, 0.96, 0.80), day_w);
        col = mix(col, col * vec3<f32>(0.76, 1.12, 1.22), 0.44 * water_shimmer);
        col += spec_col * (spec * 0.62 + fresnel * 0.16) * sky_l * water_shimmer * (1.0 - frame.rain * 0.65);
    }

    // 5) Rich lava glow
    if input.fluid == 2u {
        let pulse = 0.92 + 0.08 * sin(frame.time * 2.2 + input.position.x + input.position.z);
        col *= vec3<f32>(1.18, 0.94, 0.72) * pulse;
    }

    return Surface(vec4<f32>(max(col, vec3<f32>(0.0)), input.albedo.a));
}
