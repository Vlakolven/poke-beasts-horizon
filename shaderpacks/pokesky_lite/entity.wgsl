// PokeSky Lite v2.4 — Entities aligned with all 4 texture styles + calm dynamic light + optional 512px shadows!
override texture_mode: u32 = 0u;
override cel_shading: f32 = 0.88;
override real_shadows: bool = false;
override hand_light_reflect: f32 = 0.65;
override warm_lights: f32 = 0.55;

fn entity(input: EntityInput) -> Surface {
    let out_alpha = input.albedo.a * input.tint.a;
    // Match Minecraft's standard 0.1 cutout threshold under `coverage = "pack"` so sheep wool, chicken wings/wattles & armor never show dirty alpha-fringe glitches!
    if out_alpha < 0.1 {
        discard;
    }

    // Hide entities on upper floors above `cut_y` or lower indoor floors below `floor_y`
    let cut_rad = frame.mods[0].w;
    if cut_rad > 0.25 {
        let wp = input.position + frame.camera_position;
        let cut_y = frame.mods[0].y;
        let floor_y = frame.mods[1].x;
        let d_xz = length(wp.xz - frame.mods[0].xz);
        if wp.y > cut_y + 0.35 && d_xz < cut_rad + (wp.y - cut_y) * 0.45 {
            discard;
        }
        if wp.y < floor_y && d_xz < cut_rad + 6.0 && input.light.y < 0.55 {
            discard;
        }
    }

    let is_cel = texture_mode == 0u;
    let is_real = texture_mode == 1u;

    var raw_albedo = input.albedo.rgb;
    if is_cel && cel_shading > 0.001 && !input.full_light {
        raw_albedo = cartoonize_albedo(raw_albedo, cel_shading * 0.85);
    }

    let base = raw_albedo * input.tint.rgb * input.shade;

    var flashed = base;
    if input.overlay.a > 0.001 {
        let inv_g = vec3<f32>(1.0 / 2.2);
        let b_g = pow(max(base, vec3<f32>(0.0)), inv_g);
        let o_g = pow(max(input.overlay.rgb, vec3<f32>(0.0)), inv_g);
        flashed = pow(mix(b_g, o_g, input.overlay.a), vec3<f32>(2.2));
    }

    let lm = input.lightmap + min(input.colored_light, vec3<f32>(0.65)) * 0.45;
    var col = flashed * lm;

    if !input.full_light {
        let block_l = input.light.x;
        let sky_l = input.light.y;
        let light_dir = frame.light_direction / max(length(frame.light_direction), 0.0001);
        let view_dir = -input.position / max(length(input.position), 0.001);
        let day_w = daylight();
        let clear = 1.0 - frame.rain * 0.50;
        let n_len = length(input.normal);
        let n = select(vec3<f32>(0.0, 1.0, 0.0), input.normal / max(n_len, 0.0001), n_len > 0.001);
        let sun_sh = select(1.0, sample_light_shadow(input.position, n), real_shadows);

        if is_real {
            let ndotl = max(dot(n, light_dir), 0.0);
            let direct = sky_l * clear * sun_sh;
            let half_raw = view_dir + light_dir;
            let half_v = half_raw / max(length(half_raw), 0.001);
            let spec = pow(max(dot(n, half_v), 0.0), 32.0) * direct * 0.26;
            let sun_tint = mix(vec3<f32>(0.62, 0.78, 1.02), vec3<f32>(1.12, 1.04, 0.90), day_w);
            col = col * mix(0.72, 1.10, ndotl * direct) + sun_tint * spec;
        } else if is_cel && cel_shading > 0.001 {
            let ndotl = dot(n, light_dir);
            let lit_band = smoothstep(-0.08, 0.04, ndotl) * sun_sh;
            let hi_band = smoothstep(0.54, 0.64, ndotl) * sun_sh;
            let cel_factor = 0.46 + 0.64 * lit_band + 0.16 * hi_band;

            let shadow_tint = mix(vec3<f32>(0.66, 0.80, 1.26), vec3<f32>(1.06, 1.02, 0.93), lit_band);
            let tint_mix = mix(vec3<f32>(1.0), shadow_tint, (0.35 + 0.65 * sky_l) * (1.0 - block_l * 0.65));
            let cel_col = col * cel_factor * tint_mix;
            col = mix(col, cel_col, cel_shading);

            let fresnel = 1.0 - abs(dot(view_dir, n));
            let rim = smoothstep(0.54, 0.66, fresnel) * smoothstep(-0.24, 0.30, ndotl) * sun_sh * select(0.0, 1.0, n_len > 0.001);
            let rim_tint = mix(vec3<f32>(0.52, 0.74, 1.08), vec3<f32>(1.14, 1.02, 0.78), day_w);
            col += flashed * rim_tint * rim * (0.25 + 0.75 * sky_l) * cel_shading * clear * 0.62;
        } else if real_shadows {
            col *= mix(0.65, 1.0, sun_sh);
        }

        if hand_light_reflect > 0.001 {
            let dyn_l = min(max(input.colored_light, vec3<f32>(0.0)), vec3<f32>(0.75));
            let d_att = exp(-length(input.position) * 0.22);
            col += flashed * dyn_l * d_att * 0.24 * hand_light_reflect;
        }

        if warm_lights > 0.001 {
            let torch = pow(block_l, 1.8) * warm_lights;
            col *= mix(vec3<f32>(1.0), vec3<f32>(1.12, 0.97, 0.80), torch * 0.60);
        }

        let night = nightfall();
        if night > 0.01 && sky_l > 0.05 {
            let moon_fill = sky_l * sky_l * night * (1.0 - block_l * 0.75);
            col += flashed * vec3<f32>(0.024, 0.038, 0.078) * moon_fill;
        }
    }

    return Surface(vec4<f32>(max(col, vec3<f32>(0.0)), out_alpha));
}
