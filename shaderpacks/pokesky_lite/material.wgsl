// PokeSky Lite v2.2 — True Zelda Cartoonized Textures (mipmap brush smoothing + tonal bands),
// Realistic Water (refraction, depth absorption, shoreline foam, caustics & Fresnel sky reflection),
// and Light-Reflecting Ground / Wet Rain Puddles — zero extra render passes, 0% extra terrain RAM!
override realistic_textures: bool = false;
override cartoon_textures: bool = true;
override cel_shading: f32 = 0.88;
override real_shadows: bool = false;
override hand_light_reflect: f32 = 1.0;
override water_realism: f32 = 0.90;
override ground_reflect: f32 = 0.70;
override warm_lights: f32 = 0.55;

fn material(input: MaterialInput) -> Surface {
    let is_foliage = input.material >= 1u && input.material <= 3u;
    if !input.translucent {
        set_surface(input.normal, 0.0, select(0.0, 1.0, is_foliage));
    }

    let block_l = input.light.x;
    let sky_l = input.light.y;
    let light_dir = frame.light_direction / max(length(frame.light_direction), 0.0001);
    let view_dir = -input.position / max(length(input.position), 0.001);
    let world_p = input.position + frame.camera_position;
    let day_w = daylight();
    let clear = 1.0 - frame.rain * 0.55;

    // =========================================================================
    // A) REALISTIC WATER (refraction + real water depth + foam + caustics + Fresnel sky reflection)
    // =========================================================================
    if input.fluid == 1u && water_realism > 0.001 {
        let t = frame.time;
        // 3 layered flowing analytical waves for smooth natural water normals
        let p_w = world_p.xz;
        let flow = WIND_DIR * (t * 0.85);
        let ph1 = p_w.x * 2.1 + p_w.y * 1.4 - t * 1.85;
        let ph2 = p_w.y * 3.1 - p_w.x * 1.9 + t * 1.45;
        let ph3 = dot(p_w, WIND_SIDE) * 4.4 + dot(p_w, WIND_DIR) * 2.6 - t * 2.55;

        let nx = cos(ph1) * 0.048 - cos(ph2) * 0.034 + cos(ph3) * 0.022;
        let nz = cos(ph1) * 0.032 + cos(ph2) * 0.050 - cos(ph3) * 0.020;
        let wave_scale = 0.70 + 0.60 * frame.rain;
        let wn = normalize(vec3<f32>(nx * wave_scale, 1.0, nz * wave_scale));
        let water_n = select(input.normal, wn, input.normal.y > 0.45);

        // Top surface seen from air: full depth-based refraction, Beer-Lambert color, foam & Fresnel reflection!
        if frame.in_water < 0.5 && input.normal.y > 0.15 {
            let dim = vec2<i32>(textureDimensions(opaque_depth));
            let max_px = max(dim - vec2<i32>(1), vec2<i32>(0));
            let base_px = clamp(vec2<i32>(input.screen * vec2<f32>(dim)), vec2<i32>(0), max_px);
            let bg_d0 = textureLoad(opaque_depth, base_px, 0);
            let surf_dist = length(input.position);

            var water_depth = 6.0;
            var refr_col = vec3<f32>(0.02, 0.11, 0.18) * (0.25 + 0.75 * sky_l);
            var has_bg = false;

            if bg_d0 > 0.00001 {
                let bg_pos0 = screen_to_world(input.screen, bg_d0);
                water_depth = clamp(length(bg_pos0) - surf_dist, 0.0, 28.0);
                has_bg = true;

                // Subtle ripple refraction of the underwater riverbed / fish (clamped so above-water edges never bleed!)
                let refract_px_off = vec2<i32>(water_n.xz * clamp(water_depth * 18.0, 0.0, 14.0));
                let r_px = clamp(base_px + refract_px_off, vec2<i32>(0), max_px);
                let r_d = textureLoad(opaque_depth, r_px, 0);
                let r_ok = r_d > 0.00001 && length(screen_to_world(input.screen, r_d)) >= surf_dist - 0.06;
                let use_px = select(base_px, r_px, r_ok);
                refr_col = max(textureLoad(opaque_color, use_px, 0).rgb, vec3<f32>(0.0));

                // Shimmering sunlit caustics dancing on shallow riverbeds
                let c_uv = world_p.xz * 1.45 + flow * 0.4;
                let caust1 = abs(sin(c_uv.x * 2.2 + sin(c_uv.y * 2.5 + t * 1.6)));
                let caust2 = abs(sin(c_uv.y * 2.6 - sin(c_uv.x * 2.1 - t * 1.3)));
                let caustic = pow(clamp(1.0 - min(caust1, caust2), 0.0, 1.0), 3.5);
                let shallow_c = exp(-water_depth * 0.28) * sky_l * day_w * clear;
                refr_col += refr_col * vec3<f32>(0.75, 0.96, 1.08) * caustic * shallow_c * 0.95;
            }

            // Physical Beer-Lambert depth absorption: crystal shallow aqua -> deep ocean teal/sapphire
            let absorb = exp(-water_depth * vec3<f32>(0.42, 0.15, 0.085));
            let deep_scatter = mix(vec3<f32>(0.008, 0.025, 0.055), vec3<f32>(0.015, 0.125, 0.22), day_w) * (0.20 + 0.80 * sky_l);
            let deep_mix = 1.0 - exp(-water_depth * 0.26);
            var body_col = refr_col * mix(vec3<f32>(1.0), absorb, 0.88) + deep_scatter * deep_mix;

            // Realistic Schlick Fresnel reflection of sky, clouds, sun & moon
            let ndotv = max(dot(view_dir, water_n), 0.0);
            let fresnel = clamp(0.05 + 0.95 * pow(1.0 - ndotv, 4.2), 0.05, 0.92);
            let refl_dir = reflect(-view_dir, water_n);
            let sky_refl = eval_sky_reflection(refl_dir) * (0.18 + 0.82 * sky_l);

            // Warm torch/lantern shimmer reflected on water at night or indoors
            let half_raw = view_dir + light_dir;
            let half_v = half_raw / max(length(half_raw), 0.001);
            let spec = pow(max(dot(water_n, half_v), 0.0), 84.0) * sky_l * clear;
            let spec_col = mix(vec3<f32>(0.62, 0.78, 1.05), vec3<f32>(1.35, 1.15, 0.82), day_w);
            let torch_glint = pow(block_l, 1.6) * (0.15 + 0.45 * fresnel) * vec3<f32>(1.15, 0.72, 0.34) * warm_lights;

            var water_col = mix(body_col, sky_refl, fresnel * 0.86) + spec_col * spec * 1.15 + torch_glint;

            // Crisp organic white foam along shallow shorelines & wading creatures
            if has_bg && water_depth < 0.52 {
                let foam_noise = noise2(p_w * 3.8 + flow * 0.55);
                let shore = (1.0 - smoothstep(0.04, 0.48, water_depth)) * smoothstep(0.26, 0.72, foam_noise + (0.35 - water_depth));
                let foam_col = mix(vec3<f32>(0.24, 0.34, 0.52), vec3<f32>(0.96, 0.99, 1.04), day_w) * (0.25 + 0.75 * sky_l);
                water_col = mix(water_col, foam_col, clamp(shore * 0.78, 0.0, 0.85));
            }

            let vanilla_w = input.albedo.rgb * input.lit_tint;
            let final_w = mix(vanilla_w, water_col, water_realism);
            let out_a = select(mix(input.albedo.a, 0.82, water_realism), mix(input.albedo.a, 0.99, water_realism), has_bg);
            return Surface(vec4<f32>(max(final_w, vec3<f32>(0.0)), out_a));
        }

        // Underwater looking up or falling waterfall: crystal turquoise tint + clean sparkle
        var fall_col = input.albedo.rgb * input.lit_tint;
        fall_col = mix(fall_col, fall_col * vec3<f32>(0.72, 1.10, 1.24), 0.50 * water_realism);
        return Surface(vec4<f32>(max(fall_col, vec3<f32>(0.0)), input.albedo.a * 0.72));
    }

    // =========================================================================
    // B) DUAL TEXTURE ENGINE: REALISTIC PBR RELIEF OR ZELDA CARTOON CEL-SHADING
    // =========================================================================
    var base_albedo = input.albedo.rgb;
    var detail_diff = 0.15;
    var surf_n = input.normal;
    let use_cartoon = cartoon_textures && !realistic_textures;
    let use_cel = !realistic_textures && cel_shading > 0.001;

    // 1 hardware mipmap read used for BOTH Zelda brush smoothing AND Realistic high-pass detail + roughness!
    if ((use_cartoon && cel_shading > 0.001) || realistic_textures || ground_reflect > 0.001) && !input.translucent && input.fluid == 0u {
        let soft_tex = block_texture_level(input.uv, block_texture_lod() + 1.75);
        detail_diff = length(input.albedo.rgb - soft_tex.rgb);

        if realistic_textures && input.albedo.a > 0.85 {
            // Crisp micro-contrast sharpening + procedural normal-map bump from texture luminance gradients!
            let hp = input.albedo.rgb - soft_tex.rgb;
            base_albedo = clamp(base_albedo + hp * 0.42, vec3<f32>(0.0), vec3<f32>(1.25));

            let h_lum = luminance(input.albedo.rgb);
            let dhx = dpdx(h_lum);
            let dhy = dpdy(h_lum);
            let dpx = dpdx(input.position);
            let dpy = dpdy(input.position);
            let n_len_x = max(length(dpx), 0.002);
            let n_len_y = max(length(dpy), 0.002);
            let tang_x = dpx / n_len_x;
            let tang_y = dpy / n_len_y;
            let bump_fade = 1.0 - smoothstep(10.0, 32.0, length(input.position));
            let bump_vec = (tang_x * dhx + tang_y * dhy) * select(1.85, 0.55, is_foliage) * bump_fade;
            surf_n = normalize(input.normal - bump_vec);
        } else if use_cartoon && cel_shading > 0.001 {
            // Only blur opaque texel interiors (never bleed transparent cutout borders on flowers/leaves!)
            if soft_tex.a > 0.88 && input.albedo.a > 0.90 {
                // Erase noisy grass/stone/dirt/wood speckles while keeping crisp structural lines (bricks, windows, ores!)
                let brush_blend = mix(0.32, 0.90, 1.0 - smoothstep(0.06, 0.28, detail_diff));
                base_albedo = mix(base_albedo, soft_tex.rgb, brush_blend * cel_shading);
            }
            // Quantize texture lightness into clean hand-painted Zelda color tiers!
            base_albedo = cartoonize_albedo(base_albedo, cel_shading * 0.88);
        }
    }

    // Optional lightweight 512px real directional shadow map (disabled by default!)
    var sun_shadow = 1.0;
    if real_shadows && input.fluid == 0u && input.emission < 0.5 {
        sun_shadow = sample_light_shadow(input.position, input.normal);
    }

    var lit = input.lit_tint;
    var col = base_albedo * lit;

    if realistic_textures && input.fluid == 0u && input.emission < 0.5 {
        // Physically-inspired realistic shading with bump relief, sky/sun contrast & crisp specular!
        let ndotl = max(dot(surf_n, light_dir), 0.0);
        let direct_vis = sky_l * clear * sun_shadow;
        let sun_col = mix(vec3<f32>(0.55, 0.72, 1.05), vec3<f32>(1.18, 1.08, 0.92), day_w);
        let amb_col = mix(vec3<f32>(0.58, 0.68, 0.92), vec3<f32>(0.84, 0.92, 1.06), day_w);
        let shade_fac = mix(0.62, 1.18, ndotl * direct_vis);
        col = base_albedo * lit * mix(amb_col, sun_col, ndotl * direct_vis * 0.75) * shade_fac;

        // Micro-specular highlight from procedural relief
        let half_raw = view_dir + light_dir;
        let half_v = half_raw / max(length(half_raw), 0.001);
        let roughness = clamp(0.28 + detail_diff * 1.9, 0.18, 0.92);
        let spec_pow = mix(64.0, 10.0, roughness);
        let spec = pow(max(dot(surf_n, half_v), 0.0), spec_pow) * (1.0 - roughness * 0.75) * direct_vis;
        col += sun_col * spec * select(0.45, 0.12, is_foliage);
    } else if use_cel && input.fluid == 0u && input.emission < 0.5 {
        let l_lin = max(luminance(lit), 0.0001);
        let l_gam = pow(l_lin, 1.0 / 2.2);

        let ndotl = dot(input.normal, light_dir);
        let sky_open = smoothstep(0.58, 0.94, sky_l);
        let dir_bias = select(ndotl * 0.30, 0.10 + ndotl * 0.14, is_foliage) * sky_l * clear * sun_shadow;
        let cel_signal = clamp(l_gam * (0.72 + 0.28 * sky_open) * mix(0.66, 1.0, sun_shadow) + dir_bias, 0.0, 1.25);

        let cel_gam = cel_ramp(cel_signal);
        let cel_lin = pow(max(cel_gam, 0.0), 2.2);
        let ratio = clamp(cel_lin / l_lin, 0.34, 1.75);
        var cel_lit = lit * ratio;

        // Signature BotW cool-cobalt shadows vs warm creamy Hyrule sunlit planes
        let in_shadow = smoothstep(0.68, 0.36, cel_gam) * sky_l * (1.0 - block_l * 0.85);
        let in_sun = smoothstep(0.76, 1.02, cel_gam) * sky_l * clear * sun_shadow;
        let shadow_col = mix(vec3<f32>(0.68, 0.78, 1.18), vec3<f32>(0.62, 0.78, 1.26), day_w);
        let sun_col = mix(vec3<f32>(0.88, 0.94, 1.08), vec3<f32>(1.12, 1.05, 0.90), day_w);

        cel_lit *= mix(vec3<f32>(1.0), shadow_col, in_shadow * 0.68);
        cel_lit *= mix(vec3<f32>(1.0), sun_col, in_sun * 0.55);

        // Lush sunlit Hyrule meadow warmth on grass & tree leaves
        if is_foliage {
            let grass_pop = mix(vec3<f32>(0.82, 1.04, 1.06), vec3<f32>(1.10, 1.09, 0.84), in_sun);
            cel_lit *= mix(vec3<f32>(1.0), grass_pop, day_w * 0.42);
        }

        // Subtle crisp BotW sunlit Fresnel rim along block & hill edges
        let fresnel_r = 1.0 - abs(dot(view_dir, input.normal));
        let rim = smoothstep(0.62, 0.74, fresnel_r) * smoothstep(-0.10, 0.35, ndotl) * sky_l * clear * sun_shadow;
        let rim_tint = mix(vec3<f32>(0.45, 0.65, 1.0), vec3<f32>(1.0, 0.94, 0.76), day_w);

        let cel_col = base_albedo * cel_lit + base_albedo * rim_tint * rim * 0.20;
        col = mix(col, cel_col, cel_shading);
    } else if real_shadows && input.fluid == 0u && input.emission < 0.5 {
        col *= mix(0.60, 1.0, sun_shadow);
    }

    // Dynamic handheld light illumination + specular wall/ground reflection (torch, lantern, Astral Staff!)
    if hand_light_reflect > 0.001 && input.fluid == 0u {
        let dyn_l = max(input.colored_light, vec3<f32>(0.0));
        if dot(dyn_l, dyn_l) > 0.0004 {
            let hand_dist = length(input.position);
            let hand_facing = max(dot(surf_n, view_dir), 0.0);
            let hand_att = exp(-hand_dist * 0.15) * (0.45 + 0.55 * hand_facing);
            let smoothness_h = clamp(1.0 - detail_diff * 2.0, 0.25, 0.92);
            let hand_spec = pow(hand_facing, 12.0) * smoothstep(14.0, 0.5, hand_dist) * smoothness_h;
            col += (base_albedo * dyn_l * (1.20 * hand_att + 0.38) + dyn_l * hand_spec * 0.55) * hand_light_reflect;
        }
    }

    // =========================================================================
    // C) LIGHT-REFLECTING GROUND & FLOORS + WET RAIN PUDDLES (pure ALU, 0 FPS loss!)
    // =========================================================================
    if ground_reflect > 0.001 && input.fluid == 0u && !is_foliage && input.emission < 0.5 {
        let up_face = smoothstep(0.45, 0.92, input.normal.y);
        if up_face > 0.01 {
            // Smoother textures (stone, planks, quartz, bricks, sand) naturally reflect more light than rough cobble
            let smoothness = clamp(1.0 - detail_diff * 2.2, 0.25, 0.92);
            let ndotv = max(dot(view_dir, input.normal), 0.0);
            let fres = pow(1.0 - ndotv, 3.6);
            let half_raw = view_dir + light_dir;
            let half_v = half_raw / max(length(half_raw), 0.001);
            let ndoth = max(dot(input.normal, half_v), 0.0);

            // 1) Dry sunlit / moonlit ground sheen + soft sky grazing bounce
            let sun_sheen = pow(ndoth, 18.0 + smoothness * 28.0) * sky_l * clear;
            let sheen_col = mix(vec3<f32>(0.48, 0.66, 0.96), vec3<f32>(1.10, 0.98, 0.76), day_w);
            let sky_bounce = eval_sky_reflection(reflect(-view_dir, input.normal)) * sky_l;
            let dry_refl = (sheen_col * sun_sheen * 0.42 + sky_bounce * fres * 0.20) * smoothness * up_face;

            // 2) Warm torch / lantern floor reflection indoors & at night!
            let torch_sheen = pow(block_l, 1.4) * (0.08 + 0.36 * fres) * smoothness * up_face * warm_lights;
            col += (dry_refl + vec3<f32>(1.18, 0.80, 0.42) * torch_sheen) * ground_reflect;

            // 3) Glossy wet puddles during & after rain (`frame.wetness`, outdoors!)
            if frame.wetness > 0.01 && sky_l > 0.55 {
                let puddle_n = noise2(world_p.xz * 0.26);
                let puddle = smoothstep(0.36, 0.66, puddle_n) * frame.wetness * smoothstep(0.55, 0.92, sky_l) * up_face;
                if puddle > 0.005 {
                    let wet_rip = sin(world_p.x * 5.0 + frame.time * 4.5) * cos(world_p.z * 5.0 - frame.time * 3.8) * 0.025 * frame.rain;
                    let wet_n = normalize(vec3<f32>(wet_rip, 1.0, -wet_rip));
                    let wet_fres = clamp(0.10 + 0.85 * pow(1.0 - max(dot(view_dir, wet_n), 0.0), 3.4), 0.10, 0.88);
                    let wet_sky = eval_sky_reflection(reflect(-view_dir, wet_n));
                    // Wet ground slightly deepens albedo while adding crisp mirror-like sky & torch sheen
                    col *= (1.0 - puddle * 0.22 * ground_reflect);
                    col = mix(col, wet_sky + vec3<f32>(1.25, 0.82, 0.40) * pow(block_l, 1.5) * 0.45, puddle * wet_fres * 0.72 * ground_reflect);
                }
            }
        }
    }

    // D) Warm cozy torch / lantern / campfire block lighting & emissive boost
    if warm_lights > 0.001 {
        let torch = pow(block_l, 1.45) * warm_lights;
        let warm_tint = mix(vec3<f32>(1.0), vec3<f32>(1.20, 0.98, 0.74), torch * 0.85);
        col *= warm_tint;
        col += base_albedo * vec3<f32>(0.18, 0.09, 0.025) * torch * block_l;

        if input.emission > 0.05 {
            let em = input.emission * warm_lights;
            col += base_albedo * vec3<f32>(1.10, 0.92, 0.72) * (em * 0.36);
        }
    }

    // E) Serene cool-silver moonlight fill outdoors at night
    let night = nightfall();
    if night > 0.01 && sky_l > 0.05 {
        let moon_fill = sky_l * sky_l * night * (1.0 - block_l * 0.75);
        col += base_albedo * vec3<f32>(0.028, 0.044, 0.088) * moon_fill;
    }

    // F) Rich lava glow
    if input.fluid == 2u {
        let pulse = 0.92 + 0.08 * sin(frame.time * 2.2 + input.position.x + input.position.z);
        col *= vec3<f32>(1.18, 0.94, 0.72) * pulse;
    }

    return Surface(vec4<f32>(max(col, vec3<f32>(0.0)), input.albedo.a));
}
