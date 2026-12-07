// PokeSky Lite v2.4 — 4 Distinct Texture Styles:
//   0 = Cel-Shading (Zelda painterly brush + BotW cel bands)
//   1 = Realista (True 4-tap Sobel normal-map relief + world micro-grain + crevices + GGX specular!)
//   2 = Simple Plano (Flat clean Bare-Bones blocks with subtle bevel & zero pixel noise!)
//   3 = Vanilla (Original textures with PokeSky atmosphere, shadows & water)
// Plus realistic water, calm physically-restrained lighting, and optional 512px real shadows!
override texture_mode: u32 = 0u;
override cel_shading: f32 = 0.88;
override real_shadows: bool = false;
override hand_light_reflect: f32 = 0.65;
override water_realism: f32 = 0.90;
override ground_reflect: f32 = 0.45;
override warm_lights: f32 = 0.55;

fn material(input: MaterialInput) -> Surface {
    // Preserve vanilla cutout alpha test under `coverage = "pack"`
    if !input.translucent && input.albedo.a < 0.1 {
        discard;
    }

    // Dynamic multi-story indoor cutaway driven by PokeBeasts Dungeons Camera (`frame.mods[0..1]`)
    // Cuts ceiling/upper floors above `cut_y` AND hides lower floors below `floor_y` (keeping open-air visible!).
    let world_p = input.position + frame.camera_position;
    let cut_rad = frame.mods[0].w;
    if cut_rad > 0.25 {
        let cut_y = frame.mods[0].y;
        let floor_y = frame.mods[1].x;
        let d_xz = length(world_p.xz - frame.mods[0].xz);
        if world_p.y > cut_y && d_xz < cut_rad + (world_p.y - cut_y) * 0.45 {
            discard;
        }
        if world_p.y < floor_y && d_xz < cut_rad + 6.0 && input.light.y < 0.55 {
            discard;
        }
    }

    let is_foliage = input.material >= 1u && input.material <= 3u;
    if !input.translucent {
        set_surface(input.normal, 0.0, select(0.0, 1.0, is_foliage));
    }

    let block_l = input.light.x;
    let sky_l = input.light.y;
    let light_dir = frame.light_direction / max(length(frame.light_direction), 0.0001);
    let view_dir = -input.position / max(length(input.position), 0.001);
    let cam_dist = length(input.position);
    let day_w = daylight();
    let clear = 1.0 - frame.rain * 0.55;

    // =========================================================================
    // A) REALISTIC WATER
    // =========================================================================
    if input.fluid == 1u && water_realism > 0.001 {
        let t = frame.time;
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

        if frame.in_water < 0.5 && input.normal.y > 0.15 {
            let dim = vec2<i32>(textureDimensions(opaque_depth));
            let max_px = max(dim - vec2<i32>(1), vec2<i32>(0));
            let base_px = clamp(vec2<i32>(input.screen * vec2<f32>(dim)), vec2<i32>(0), max_px);
            let bg_d0 = textureLoad(opaque_depth, base_px, 0);

            var water_depth = 6.0;
            var refr_col = vec3<f32>(0.02, 0.11, 0.18) * (0.25 + 0.75 * sky_l);
            var has_bg = false;

            if bg_d0 > 0.00001 {
                let bg_pos0 = screen_to_world(input.screen, bg_d0);
                water_depth = clamp(length(bg_pos0) - cam_dist, 0.0, 28.0);
                has_bg = true;

                let refract_px_off = vec2<i32>(water_n.xz * clamp(water_depth * 16.0, 0.0, 12.0));
                let r_px = clamp(base_px + refract_px_off, vec2<i32>(0), max_px);
                let r_d = textureLoad(opaque_depth, r_px, 0);
                let r_ok = r_d > 0.00001 && length(screen_to_world(input.screen, r_d)) >= cam_dist - 0.06;
                let use_px = select(base_px, r_px, r_ok);
                refr_col = max(textureLoad(opaque_color, use_px, 0).rgb, vec3<f32>(0.0));

                let c_uv = world_p.xz * 1.45 + flow * 0.4;
                let caust1 = abs(sin(c_uv.x * 2.2 + sin(c_uv.y * 2.5 + t * 1.6)));
                let caust2 = abs(sin(c_uv.y * 2.6 - sin(c_uv.x * 2.1 - t * 1.3)));
                let caustic = pow(clamp(1.0 - min(caust1, caust2), 0.0, 1.0), 3.5);
                let shallow_c = exp(-water_depth * 0.28) * sky_l * day_w * clear;
                refr_col += refr_col * vec3<f32>(0.75, 0.96, 1.08) * caustic * shallow_c * 0.85;
            }

            let absorb = exp(-water_depth * vec3<f32>(0.42, 0.15, 0.085));
            let deep_scatter = mix(vec3<f32>(0.008, 0.025, 0.055), vec3<f32>(0.015, 0.125, 0.22), day_w) * (0.20 + 0.80 * sky_l);
            let deep_mix = 1.0 - exp(-water_depth * 0.26);
            let body_col = refr_col * mix(vec3<f32>(1.0), absorb, 0.88) + deep_scatter * deep_mix;

            let ndotv = max(dot(view_dir, water_n), 0.0);
            let fresnel = clamp(0.05 + 0.95 * pow(1.0 - ndotv, 4.2), 0.05, 0.90);
            let sky_refl = eval_sky_reflection(reflect(-view_dir, water_n)) * (0.18 + 0.82 * sky_l);

            let half_raw = view_dir + light_dir;
            let half_v = half_raw / max(length(half_raw), 0.001);
            let spec = pow(max(dot(water_n, half_v), 0.0), 96.0) * sky_l * clear;
            let spec_col = mix(vec3<f32>(0.58, 0.74, 1.00), vec3<f32>(1.20, 1.05, 0.78), day_w);

            var water_col = mix(body_col, sky_refl, fresnel * 0.84) + spec_col * spec * 0.90;

            if has_bg && water_depth < 0.52 {
                let foam_noise = noise2(p_w * 3.8 + flow * 0.55);
                let shore = (1.0 - smoothstep(0.04, 0.48, water_depth)) * smoothstep(0.26, 0.72, foam_noise + (0.35 - water_depth));
                let foam_col = mix(vec3<f32>(0.24, 0.34, 0.52), vec3<f32>(0.95, 0.98, 1.02), day_w) * (0.25 + 0.75 * sky_l);
                water_col = mix(water_col, foam_col, clamp(shore * 0.75, 0.0, 0.82));
            }

            let vanilla_w = input.albedo.rgb * input.lit_tint;
            let final_w = mix(vanilla_w, water_col, water_realism);
            let out_a = select(mix(input.albedo.a, 0.82, water_realism), mix(input.albedo.a, 0.99, water_realism), has_bg);
            return Surface(vec4<f32>(max(final_w, vec3<f32>(0.0)), out_a));
        }

        var fall_col = input.albedo.rgb * input.lit_tint;
        fall_col = mix(fall_col, fall_col * vec3<f32>(0.72, 1.10, 1.24), 0.50 * water_realism);
        return Surface(vec4<f32>(max(fall_col, vec3<f32>(0.0)), input.albedo.a * 0.72));
    }

    // =========================================================================
    // B) 4-MODE TEXTURE ENGINE (0=Cel-Shading, 1=Realista PBR, 2=Simple Plano, 3=Vanilla)
    // =========================================================================
    var base_albedo = input.albedo.rgb;
    var detail_diff = 0.15;
    var surf_n = input.normal;
    var crevice_ao = 1.0;
    var rough = 0.65;

    let is_cel = texture_mode == 0u;
    let is_real = texture_mode == 1u;
    let is_flat = texture_mode == 2u;

    if !input.translucent && input.fluid == 0u {
        let base_lod = block_texture_lod();
        if is_flat {
            // SIMPLE PLANO (Bare Bones / Plastic): collapse each block to its clean solid flat color!
            let flat_tex = block_texture_level(input.uv, base_lod + 4.5);
            if flat_tex.a > 0.75 && input.albedo.a > 0.85 {
                let bf = fract(world_p);
                let edge_x = min(bf.x, 1.0 - bf.x);
                let edge_y = min(bf.y, 1.0 - bf.y);
                let edge_z = min(bf.z, 1.0 - bf.z);
                let min_e = select(
                    min(edge_x, edge_z),
                    min(edge_y, select(edge_x, edge_z, abs(input.normal.x) > 0.5)),
                    abs(input.normal.y) < 0.5,
                );
                let bevel = 0.94 + 0.06 * smoothstep(0.0, 0.07, min_e);
                base_albedo = flat_tex.rgb * bevel;
            }
        } else if is_real {
            // REALISTA PBR: Real 4-tap offset Sobel bump map (works on NEAREST 16x16 textures!) + world micro-grain!
            let soft_tex = block_texture_level(input.uv, base_lod + 1.6);
            let hp = input.albedo.rgb - soft_tex.rgb;
            detail_diff = length(hp);

            // Micro-grain procedural rock/wood/earth texture in world space (makes close blocks genuinely tactile!)
            let g_uv = select(world_p.xz, world_p.xy + vec2<f32>(world_p.z, 0.0), abs(input.normal.y) < 0.5);
            let micro1 = noise2(g_uv * 22.0) - 0.5;
            let micro2 = noise2(g_uv * 48.0) - 0.5;
            let micro_fade = 1.0 - smoothstep(10.0, 34.0, cam_dist);
            let micro_h = (micro1 * 0.65 + micro2 * 0.35) * micro_fade;

            // True 4-tap UV Sobel height gradients on the block atlas (never zero inside a texel!)
            let duv = max(abs(dpdx(input.uv)) + abs(dpdy(input.uv)), vec2<f32>(0.00018));
            let step_uv = clamp(duv * 1.35, vec2<f32>(0.00020), vec2<f32>(0.0022));
            let hl = luminance(block_texture_level(input.uv - vec2<f32>(step_uv.x, 0.0), base_lod + 0.5).rgb);
            let hr = luminance(block_texture_level(input.uv + vec2<f32>(step_uv.x, 0.0), base_lod + 0.5).rgb);
            let hu = luminance(block_texture_level(input.uv - vec2<f32>(0.0, step_uv.y), base_lod + 0.5).rgb);
            let hd = luminance(block_texture_level(input.uv + vec2<f32>(0.0, step_uv.y), base_lod + 0.5).rgb);

            // Build local tangent frame from geometric normal (works on every cube face cleanly!)
            let up_ref = select(vec3<f32>(0.0, 1.0, 0.0), vec3<f32>(0.0, 0.0, 1.0), abs(input.normal.y) > 0.9);
            let tang = normalize(cross(up_ref, input.normal));
            let bitang = cross(input.normal, tang);
            let bump_amp = select(3.6, 1.1, is_foliage) * micro_fade;
            let gx = (hr - hl) * bump_amp + (noise2((g_uv + vec2<f32>(0.02, 0.0)) * 26.0) - noise2((g_uv - vec2<f32>(0.02, 0.0)) * 26.0)) * 0.45 * micro_fade;
            let gy = (hd - hu) * bump_amp + (noise2((g_uv + vec2<f32>(0.0, 0.02)) * 26.0) - noise2((g_uv - vec2<f32>(0.0, 0.02)) * 26.0)) * 0.45 * micro_fade;
            surf_n = normalize(input.normal - tang * gx - bitang * gy);

            // Deepen dark mortar crevices & sharpen micro-detail + micro-grain!
            let h_center = luminance(input.albedo.rgb);
            let h_avg = (hl + hr + hu + hd) * 0.25;
            crevice_ao = clamp(1.0 - max(h_avg - h_center, 0.0) * 2.4, 0.62, 1.0);
            rough = clamp(0.24 + detail_diff * 2.1, 0.16, 0.90);
            base_albedo = clamp(base_albedo * (1.0 + micro_h * 0.16) + hp * 0.45, vec3<f32>(0.0), vec3<f32>(1.20)) * crevice_ao;
        } else if (is_cel && cel_shading > 0.001) || ground_reflect > 0.001 {
            let soft_tex = block_texture_level(input.uv, base_lod + 1.75);
            detail_diff = length(input.albedo.rgb - soft_tex.rgb);
            if is_cel && cel_shading > 0.001 {
                if soft_tex.a > 0.88 && input.albedo.a > 0.90 {
                    let brush_blend = mix(0.32, 0.90, 1.0 - smoothstep(0.06, 0.28, detail_diff));
                    base_albedo = mix(base_albedo, soft_tex.rgb, brush_blend * cel_shading);
                }
                base_albedo = cartoonize_albedo(base_albedo, cel_shading * 0.88);
            }
        }
    }

    var sun_shadow = 1.0;
    if real_shadows && input.fluid == 0u && input.emission < 0.5 {
        sun_shadow = sample_light_shadow(input.position, input.normal);
    }

    let lit = input.lit_tint;
    var col = base_albedo * lit;

    if is_real && input.fluid == 0u && input.emission < 0.5 {
        // True PBR-inspired shading driven by the 4-tap Sobel bump normal!
        let ndotl_bump = max(dot(surf_n, light_dir), 0.0);
        let ndotl_geom = max(dot(input.normal, light_dir), 0.0);
        let relief_ratio = clamp((0.35 + ndotl_bump * 0.95) / max(0.35 + ndotl_geom * 0.95, 0.2), 0.58, 1.42);
        let direct_vis = sky_l * clear * sun_shadow;
        let sun_col = mix(vec3<f32>(0.62, 0.76, 1.02), vec3<f32>(1.14, 1.05, 0.92), day_w);
        let amb_col = mix(vec3<f32>(0.68, 0.76, 0.94), vec3<f32>(0.88, 0.94, 1.04), day_w);

        col = base_albedo * lit * mix(amb_col, sun_col, ndotl_bump * direct_vis * 0.65) * mix(1.0, relief_ratio, 0.78 * direct_vis + 0.22);
        col *= mix(0.62, 1.0, sun_shadow);

        // Microfacet Blinn-Phong specular highlight from bumpy normal
        let half_raw = view_dir + light_dir;
        let half_v = half_raw / max(length(half_raw), 0.001);
        let spec_pow = mix(72.0, 12.0, rough);
        let spec = pow(max(dot(surf_n, half_v), 0.0), spec_pow) * (1.0 - rough * 0.75) * direct_vis;
        col += sun_col * spec * select(0.42, 0.10, is_foliage);
    } else if is_cel && cel_shading > 0.001 && input.fluid == 0u && input.emission < 0.5 {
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

        let in_shadow = smoothstep(0.68, 0.36, cel_gam) * sky_l * (1.0 - block_l * 0.85);
        let in_sun = smoothstep(0.76, 1.02, cel_gam) * sky_l * clear * sun_shadow;
        let shadow_col = mix(vec3<f32>(0.68, 0.78, 1.18), vec3<f32>(0.62, 0.78, 1.26), day_w);
        let sun_col = mix(vec3<f32>(0.88, 0.94, 1.08), vec3<f32>(1.12, 1.05, 0.90), day_w);

        cel_lit *= mix(vec3<f32>(1.0), shadow_col, in_shadow * 0.68);
        cel_lit *= mix(vec3<f32>(1.0), sun_col, in_sun * 0.55);

        if is_foliage {
            let grass_pop = mix(vec3<f32>(0.82, 1.04, 1.06), vec3<f32>(1.10, 1.09, 0.84), in_sun);
            cel_lit *= mix(vec3<f32>(1.0), grass_pop, day_w * 0.42);
        }

        let fresnel_r = 1.0 - abs(dot(view_dir, input.normal));
        let rim = smoothstep(0.62, 0.74, fresnel_r) * smoothstep(-0.10, 0.35, ndotl) * sky_l * clear * sun_shadow;
        let rim_tint = mix(vec3<f32>(0.45, 0.65, 1.0), vec3<f32>(1.0, 0.94, 0.76), day_w);

        let cel_col = base_albedo * cel_lit + base_albedo * rim_tint * rim * 0.18;
        col = mix(col, cel_col, cel_shading);
    } else if real_shadows && input.fluid == 0u && input.emission < 0.5 {
        col *= mix(0.62, 1.0, sun_shadow);
    }

    // =========================================================================
    // C) CALM, NATURAL GROUND SPECULAR + WET RAIN PUDDLES (no overblown glare!)
    // =========================================================================
    if ground_reflect > 0.001 && input.fluid == 0u && !is_foliage && input.emission < 0.5 {
        let up_face = smoothstep(0.55, 0.94, surf_n.y);
        if up_face > 0.01 {
            let smoothness = clamp(1.0 - detail_diff * 2.4, 0.20, 0.82);
            let ndotv = max(dot(view_dir, surf_n), 0.0);
            let fres = pow(1.0 - ndotv, 4.0);
            let half_raw = view_dir + light_dir;
            let half_v = half_raw / max(length(half_raw), 0.001);
            let ndoth = max(dot(surf_n, half_v), 0.0);

            let sun_sheen = pow(ndoth, 28.0 + smoothness * 28.0) * sky_l * clear * sun_shadow;
            let sheen_col = mix(vec3<f32>(0.46, 0.62, 0.92), vec3<f32>(1.02, 0.92, 0.74), day_w);
            let sky_bounce = eval_sky_reflection(reflect(-view_dir, surf_n)) * sky_l;
            let dry_refl = (sheen_col * sun_sheen * 0.24 + sky_bounce * fres * 0.11) * smoothness * up_face;
            col += dry_refl * ground_reflect;

            if frame.wetness > 0.01 && sky_l > 0.55 {
                let puddle_n = noise2(world_p.xz * 0.26);
                let puddle = smoothstep(0.40, 0.68, puddle_n) * frame.wetness * smoothstep(0.55, 0.92, sky_l) * up_face;
                if puddle > 0.005 {
                    let wet_rip = sin(world_p.x * 5.0 + frame.time * 4.5) * cos(world_p.z * 5.0 - frame.time * 3.8) * 0.02 * frame.rain;
                    let wet_n = normalize(vec3<f32>(wet_rip, 1.0, -wet_rip));
                    let wet_fres = clamp(0.08 + 0.75 * pow(1.0 - max(dot(view_dir, wet_n), 0.0), 3.6), 0.08, 0.78);
                    let wet_sky = eval_sky_reflection(reflect(-view_dir, wet_n));
                    col *= (1.0 - puddle * 0.18 * ground_reflect);
                    col = mix(col, wet_sky, puddle * wet_fres * 0.58 * ground_reflect);
                }
            }
        }
    }

    // =========================================================================
    // D) RESTRAINED, STABLE DYNAMIC HAND LIGHT & WARM BLOCK LIGHTING (zero neon blowouts!)
    // =========================================================================
    if hand_light_reflect > 0.001 && input.fluid == 0u {
        // Clamp dynamic light so it NEVER overexposes or forms a weird moving spotlight ring!
        let dyn_l = min(max(input.colored_light, vec3<f32>(0.0)), vec3<f32>(0.85));
        let d_att = exp(-cam_dist * 0.22);
        col += base_albedo * dyn_l * (0.28 * d_att + 0.08) * hand_light_reflect;
    }

    if warm_lights > 0.001 {
        // Subtle warm tint on placed torches/lanterns (never doubles brightness!)
        let torch = pow(block_l, 1.8) * warm_lights;
        col *= mix(vec3<f32>(1.0), vec3<f32>(1.12, 0.97, 0.80), torch * 0.65);
        if input.emission > 0.05 {
            col += base_albedo * vec3<f32>(1.02, 0.88, 0.72) * (input.emission * warm_lights * 0.18);
        }
    }

    // E) Serene moonlight fill outdoors at night
    let night = nightfall();
    if night > 0.01 && sky_l > 0.05 {
        let moon_fill = sky_l * sky_l * night * (1.0 - block_l * 0.75);
        col += base_albedo * vec3<f32>(0.024, 0.038, 0.078) * moon_fill;
    }

    // F) Rich lava glow
    if input.fluid == 2u {
        let pulse = 0.94 + 0.06 * sin(frame.time * 2.2 + input.position.x + input.position.z);
        col *= vec3<f32>(1.14, 0.92, 0.72) * pulse;
    }

    return Surface(vec4<f32>(max(col, vec3<f32>(0.0)), input.albedo.a));
}
