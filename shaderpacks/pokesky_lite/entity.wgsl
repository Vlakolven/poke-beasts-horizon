// PokeSky Lite v2.2 — Cartoonized Zelda Breath of the Wild cel-shading & bold rim-light
// for players, animals, monsters, and all 20 custom 3D PokeBeasts!
override realistic_textures: bool = false;
override cartoon_textures: bool = true;
override cel_shading: f32 = 0.88;
override real_shadows: bool = false;
override hand_light_reflect: f32 = 1.0;
override warm_lights: f32 = 0.55;

fn entity(input: EntityInput) -> Surface {
    var raw_albedo = input.albedo.rgb;
    let use_cartoon = cartoon_textures && !realistic_textures;
    if use_cartoon && cel_shading > 0.001 && !input.full_light {
        raw_albedo = cartoonize_albedo(raw_albedo, cel_shading * 0.85);
    }

    let base = raw_albedo * input.tint.rgb * input.shade;

    // Replicate vanilla hurt / creeper / TNT flash in gamma 2.2 space before lighting
    var flashed = base;
    if input.overlay.a > 0.001 {
        let inv_g = vec3<f32>(1.0 / 2.2);
        let b_g = pow(max(base, vec3<f32>(0.0)), inv_g);
        let o_g = pow(max(input.overlay.rgb, vec3<f32>(0.0)), inv_g);
        flashed = pow(mix(b_g, o_g, input.overlay.a), vec3<f32>(2.2));
    }

    let lm = input.lightmap + input.colored_light;
    var col = flashed * lm;

    // Keep full-bright glowing eyes/emissive layers untouched
    if !input.full_light {
        let block_l = input.light.x;
        let sky_l = input.light.y;
        let light_dir = frame.light_direction / max(length(frame.light_direction), 0.0001);
        let view_dir = -input.position / max(length(input.position), 0.001);
        let day_w = daylight();
        let clear = 1.0 - frame.rain * 0.50;

        let sun_sh = select(1.0, sample_light_shadow(input.position, input.normal), real_shadows);

        // 1) Dual mode: Realistic PBR-style specular OR Breath of the Wild cel-shading!
        if realistic_textures {
            let ndotl = max(dot(input.normal, light_dir), 0.0);
            let direct = sky_l * clear * sun_sh;
            let half_raw = view_dir + light_dir;
            let half_v = half_raw / max(length(half_raw), 0.001);
            let spec = pow(max(dot(input.normal, half_v), 0.0), 28.0) * direct * 0.35;
            let sun_tint = mix(vec3<f32>(0.62, 0.78, 1.05), vec3<f32>(1.14, 1.05, 0.90), day_w);
            col = col * mix(0.68, 1.12, ndotl * direct) + sun_tint * spec;
        } else if cel_shading > 0.001 {
            let ndotl = dot(input.normal, light_dir);
            let lit_band = smoothstep(-0.08, 0.04, ndotl) * sun_sh;
            let hi_band = smoothstep(0.54, 0.64, ndotl) * sun_sh;
            let cel_factor = 0.46 + 0.64 * lit_band + 0.16 * hi_band;

            let shadow_tint = mix(vec3<f32>(0.66, 0.80, 1.26), vec3<f32>(1.06, 1.02, 0.93), lit_band);
            let tint_mix = mix(vec3<f32>(1.0), shadow_tint, (0.35 + 0.65 * sky_l) * (1.0 - block_l * 0.65));
            let cel_col = col * cel_factor * tint_mix;
            col = mix(col, cel_col, cel_shading);

            // Signature BotW hard-stepped sunlit rim edge around character & creature silhouettes!
            let fresnel = 1.0 - abs(dot(view_dir, input.normal));
            let rim = smoothstep(0.50, 0.60, fresnel) * smoothstep(-0.24, 0.30, ndotl) * sun_sh;
            let rim_tint = mix(vec3<f32>(0.52, 0.74, 1.08), vec3<f32>(1.14, 1.02, 0.78), day_w);
            col += flashed * rim_tint * rim * (0.25 + 0.75 * sky_l) * cel_shading * clear * 0.78;
        } else if real_shadows {
            col *= mix(0.65, 1.0, sun_sh);
        }

        // Dynamic handheld light bounce on nearby animals/creatures
        if hand_light_reflect > 0.001 {
            let dyn_l = max(input.colored_light, vec3<f32>(0.0));
            let hand_facing = max(dot(input.normal, view_dir), 0.0);
            let hand_att = exp(-length(input.position) * 0.16) * (0.45 + 0.55 * hand_facing);
            col += flashed * dyn_l * hand_att * 0.85 * hand_light_reflect;
        }

        // 2) Warm torchlight consistency with terrain
        if warm_lights > 0.001 {
            let torch = pow(block_l, 1.45) * warm_lights;
            col *= mix(vec3<f32>(1.0), vec3<f32>(1.18, 0.98, 0.76), torch * 0.80);
        }

        // 3) Subtle moonlit fill at night so dark mobs & PokeBeasts stay crisp
        let night = nightfall();
        if night > 0.01 && sky_l > 0.05 {
            let moon_fill = sky_l * sky_l * night * (1.0 - block_l * 0.75);
            col += flashed * vec3<f32>(0.028, 0.044, 0.088) * moon_fill;
        }
    }

    return Surface(vec4<f32>(max(col, vec3<f32>(0.0)), input.albedo.a * input.tint.a));
}
