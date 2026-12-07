// PokeSky Lite v2.2 — Edge-preserving bilateral cartoon smoother (Zelda painterly look),
// Toggleable grouped-shape & character ink outlines (never per-block grid!), Hyrule aerial mist,
// and visible 3D world-space flowing wind ribbons & drifting sunlit wind motes!
override realistic_textures: bool = false;
override cartoon_textures: bool = true;
override cel_shading: f32 = 0.88;
override contact_shadows: bool = true;
override enable_outlines: bool = true;
override ink_outlines: f32 = 0.80;
override botw_mist: f32 = 0.55;
override wind_particles: f32 = 0.95;

fn linear_dist(uv: vec2<f32>, d: f32) -> f32 {
    if d <= 0.00001 {
        return 140.0;
    }
    return min(length(view_position(uv, d)), 140.0);
}

fn post(input: PostInput) -> vec4<f32> {
    var col = max(input.color.rgb, vec3<f32>(0.0));
    let scene_dist = linear_dist(input.uv, input.depth);
    let px = 1.0 / frame.resolution;
    let day_w = daylight();
    let low = sun_low();
    let outdoor = select(0.0, smoothstep(0.28, 0.72, frame.eye_light_smooth.y), frame.dimension == 0);

    // Sample 4 cardinal depth neighbors once — shared by cartoon bilateral smoothing & outer silhouettes!
    let uv_l = input.uv - vec2<f32>(px.x, 0.0);
    let uv_r = input.uv + vec2<f32>(px.x, 0.0);
    let uv_u = input.uv - vec2<f32>(0.0, px.y);
    let uv_d = input.uv + vec2<f32>(0.0, px.y);

    var dl = scene_dist;
    var dr = scene_dist;
    var du = scene_dist;
    var dd = scene_dist;
    var dr_raw = input.depth;
    var dd_raw = input.depth;
    let use_cartoon = cartoon_textures && !realistic_textures;
    let need_neighbors = input.depth > 0.00001 && ((use_cartoon && cel_shading > 0.001) || contact_shadows || (enable_outlines && ink_outlines > 0.001));
    if need_neighbors {
        let dl_raw = depth_at(uv_l);
        dr_raw = depth_at(uv_r);
        let du_raw = depth_at(uv_u);
        dd_raw = depth_at(uv_d);
        dl = linear_dist(uv_l, dl_raw);
        dr = linear_dist(uv_r, dr_raw);
        du = linear_dist(uv_u, du_raw);
        dd = linear_dist(uv_d, dd_raw);
    }

    // 0) Soft contact shadows under entities, creatures & block corners (4 wide depth taps, ~0 FPS cost!)
    if contact_shadows && input.depth > 0.00001 && scene_dist < 42.0 {
        let rad = clamp(4.0 / max(scene_dist, 1.5), 1.5, 6.0);
        let off = px * rad;
        let c1 = linear_dist(input.uv + vec2<f32>(off.x, -off.y), depth_at(input.uv + vec2<f32>(off.x, -off.y)));
        let c2 = linear_dist(input.uv + vec2<f32>(-off.x, -off.y), depth_at(input.uv + vec2<f32>(-off.x, -off.y)));
        let c3 = linear_dist(input.uv + vec2<f32>(0.0, -off.y * 1.4), depth_at(input.uv + vec2<f32>(0.0, -off.y * 1.4)));
        let c4 = linear_dist(input.uv + vec2<f32>(off.x, off.y), depth_at(input.uv + vec2<f32>(off.x, off.y)));

        // Nearby occluders slightly closer than the current ground/wall surface cast soft grounded contact AO!
        var occ = 0.0;
        for (var k = 0; k < 4; k++) {
            var sd = c1;
            if k == 1 { sd = c2; }
            if k == 2 { sd = c3; }
            if k == 3 { sd = c4; }
            let diff = scene_dist - sd;
            if diff > 0.06 && diff < 1.65 {
                occ += smoothstep(1.65, 0.12, diff);
            }
        }
        let ao_fade = 1.0 - smoothstep(18.0, 40.0, scene_dist);
        let contact_ao = clamp(occ * 0.115 * ao_fade, 0.0, 0.38);
        let ao_tint = mix(vec3<f32>(0.76, 0.82, 0.96), vec3<f32>(0.80, 0.80, 0.84), select(0.0, 1.0, realistic_textures));
        col *= mix(vec3<f32>(1.0), ao_tint * (1.0 - contact_ao), contact_ao * 1.35);
    }

    // 1) Fast 4-tap edge-preserving bilateral cartoon smoother (skipped when Realistic Textures is ON!)
    if use_cartoon && cel_shading > 0.001 && input.depth > 0.00001 && scene_dist < 42.0 {
        let cl = max(textureSampleLevel(previous, nearest_sampler, uv_l, 0.0).rgb, vec3<f32>(0.0));
        let cr = max(textureSampleLevel(previous, nearest_sampler, uv_r, 0.0).rgb, vec3<f32>(0.0));
        let cu = max(textureSampleLevel(previous, nearest_sampler, uv_u, 0.0).rgb, vec3<f32>(0.0));
        let cd = max(textureSampleLevel(previous, nearest_sampler, uv_d, 0.0).rgb, vec3<f32>(0.0));

        // Only smooth pixels on the same surface depth with similar tone (never blurs silhouettes or crisp details!)
        let d_tol = 0.14 + scene_dist * 0.015;
        let wl = smoothstep(0.22, 0.03, length(cl - col)) * select(0.0, 1.0, abs(dl - scene_dist) < d_tol);
        let wr = smoothstep(0.22, 0.03, length(cr - col)) * select(0.0, 1.0, abs(dr - scene_dist) < d_tol);
        let wu = smoothstep(0.22, 0.03, length(cu - col)) * select(0.0, 1.0, abs(du - scene_dist) < d_tol);
        let wd = smoothstep(0.22, 0.03, length(cd - col)) * select(0.0, 1.0, abs(dd - scene_dist) < d_tol);

        let w_sum = 1.0 + wl + wr + wu + wd;
        let smooth_c = (col + cl * wl + cr * wr + cu * wu + cd * wd) / w_sum;
        let smooth_fade = (1.0 - smoothstep(18.0, 40.0, scene_dist)) * cel_shading * 0.78;
        col = mix(col, smooth_c, smooth_fade);
    }

    // 2) Toggleable Outer Silhouettes: outlines characters, creatures, objects & grouped block structures
    //    as ONE unified silhouette — NEVER individual coplanar blocks in a wall or floor!
    if enable_outlines && ink_outlines > 0.001 && input.depth > 0.00001 && scene_dist < 70.0 {
        // Balanced depth jump cancels flat ground slopes & adjacent coplanar blocks while catching every outer silhouette!
        let jump_x = max(dr - scene_dist, dl - scene_dist) - abs(min(dr - scene_dist, dl - scene_dist));
        let jump_y = max(dd - scene_dist, du - scene_dist) - abs(min(dd - scene_dist, du - scene_dist));
        let rel_jump = max(jump_x, jump_y) / max(scene_dist, 1.0);

        let texel = vec2<i32>(input.uv * frame.resolution);
        let s0 = surface_at(texel);

        // Characters, PokeBeasts, animals & objects (`!s0.present`) get extra-crisp silhouette detection
        // even when standing right in front of terrain!
        var sil_edge = select(
            smoothstep(0.038, 0.115, rel_jump),
            smoothstep(0.062, 0.165, rel_jump),
            s0.present,
        );

        // For grouped blocks: ONLY outline convex exterior corners where the combined structure turns away
        // (adjacent blocks on the same face have dot(n0, n1) == 1.0 -> ZERO grid lines!).
        var corner_edge = 0.0;
        if s0.present {
            let sx = surface_at(texel + vec2<i32>(1, 0));
            let sy = surface_at(texel + vec2<i32>(0, 1));
            let is_foliage = s0.data > 0.5;
            // Tree crowns & grass clusters outline cleanly around their outer shape, softened inside foliage
            sil_edge *= select(1.0, 0.52, is_foliage);

            if !is_foliage {
                let w0 = view_position(input.uv, input.depth);
                if sx.present && abs(dr - scene_dist) < 0.85 {
                    let dnx = 1.0 - max(dot(s0.normal, sx.normal), 0.0);
                    if dnx > 0.35 {
                        let wx = view_position(uv_r, dr_raw);
                        // Convex outer edge of the combined block group only (ignores concave interior room corners)
                        if dot(s0.normal, wx - w0) < -0.0015 {
                            corner_edge = max(corner_edge, smoothstep(0.35, 0.62, dnx));
                        }
                    }
                }
                if sy.present && abs(dd - scene_dist) < 0.85 {
                    let dny = 1.0 - max(dot(s0.normal, sy.normal), 0.0);
                    if dny > 0.35 {
                        let wy = view_position(uv_d, dd_raw);
                        if dot(s0.normal, wy - w0) < -0.0015 {
                            corner_edge = max(corner_edge, smoothstep(0.35, 0.62, dny));
                        }
                    }
                }
            }
            corner_edge *= 0.62;
        }

        let dist_fade = (1.0 - smoothstep(28.0, 68.0, scene_dist)) * (1.0 - frame.in_water * 0.85);
        let edge = clamp(max(sil_edge, corner_edge) * ink_outlines, 0.0, 1.0) * dist_fade;
        let ink_tint = mix(vec3<f32>(0.11, 0.14, 0.24), vec3<f32>(0.05, 0.08, 0.16), nightfall());
        col = mix(col, col * ink_tint, edge * 0.88);
    }

    // 3) Sweeping Breath of the Wild pastel aerial perspective mist on distant hills & mountains
    if botw_mist > 0.001 && outdoor > 0.01 && input.depth > 0.00001 && frame.in_water < 0.2 && frame.in_lava < 0.2 {
        let mist_fac = smoothstep(32.0, 132.0, scene_dist) * botw_mist * outdoor * 0.36;
        let day_mist = vec3<f32>(0.44, 0.72, 0.96);
        let set_mist = vec3<f32>(0.96, 0.52, 0.34);
        let nht_mist = vec3<f32>(0.04, 0.08, 0.18);
        var mist_col = mix(nht_mist, mix(day_mist, set_mist, low * 0.85), day_w);
        mist_col = mix(mist_col, vec3<f32>(0.24, 0.30, 0.38), frame.rain * 0.75);
        col = mix(col, mist_col, mist_fac);
    }

    // 4) Visible 3D world-space flowing wind ribbons & drifting sunlit wind motes (outdoors in Overworld!)
    let wind_vis = wind_particles * outdoor * (1.0 - frame.in_water) * (1.0 - frame.in_lava);
    if wind_vis > 0.001 {
        let p_near = view_position(input.uv, 0.5);
        let p_far = view_position(input.uv, 0.001);
        let ray_raw = p_far - p_near;
        let ray_dir = ray_raw / max(length(ray_raw), 0.0001);

        let rain_speed = 1.0 + frame.rain * 0.55;
        let t = frame.time;

        let ribbon_base = mix(
            vec3<f32>(0.54, 0.74, 1.02),
            mix(vec3<f32>(0.98, 1.00, 1.06), vec3<f32>(1.14, 0.82, 0.54), low),
            day_w,
        );
        let mote_base = mix(
            vec3<f32>(0.68, 0.96, 0.86),
            mix(vec3<f32>(1.08, 1.00, 0.80), vec3<f32>(1.18, 0.78, 0.46), low),
            day_w,
        );

        var wind_accum = vec3<f32>(0.0);

        for (var i = 0; i < 3; i++) {
            let fi = f32(i);
            let d_shell = 7.5 + fi * 7.8;
            if d_shell < scene_dist + 3.0 {
                let speed = (4.6 + fi * 0.85) * rain_speed;
                let flow_off = vec3<f32>(WIND_DIR.x, 0.0, WIND_DIR.y) * (t * speed);
                let cam_f = frame.camera_position - flow_off;
                let sample_p = cam_f + ray_dir * d_shell;
                let cell = floor(sample_p / 7.0);
                let h = hash33(cell + vec3<f32>(fi * 17.0, 0.0, fi * 11.0));

                let thresh = mix(0.48, 0.30, frame.rain);
                if h.x > thresh {
                    let rc = (cell + vec3<f32>(0.5, 0.28 + h.y * 0.44, 0.5)) * 7.0;
                    let proj = dot(rc - cam_f, ray_dir);
                    if proj > 2.2 && proj < scene_dist - 0.35 {
                        let q = cam_f + ray_dir * proj - rc;
                        let along = dot(q.xz, WIND_DIR);
                        let across = dot(q.xz, WIND_SIDE);
                        let wave_y = 0.28 * sin(along * 1.45 + h.z * 6.28318 + t * 2.4);
                        let r_perp = length(vec2<f32>(across, q.y - wave_y));

                        let u_norm = clamp(along / 1.95, -1.0, 1.0);
                        let len_fade = max(1.0 - u_norm * u_norm, 0.0);
                        let thick = (0.055 + proj * 0.0028) * (0.28 + 0.72 * len_fade);
                        let streak = smoothstep(thick, thick * 0.16, r_perp) * len_fade * len_fade;

                        let life = 0.48 + 0.52 * sin(t * 1.15 + h.z * 23.0 + fi * 2.1);
                        let depth_fade = (1.0 - fi * 0.20) * smoothstep(2.2, 4.5, proj);
                        wind_accum += ribbon_base * streak * life * depth_fade * 0.56;
                    }
                }
            }
        }

        for (var j = 0; j < 3; j++) {
            let fj = f32(j);
            let m_shell = 4.2 + fj * 5.2;
            if m_shell < scene_dist + 1.8 {
                let m_speed = (2.6 + fj * 0.55) * rain_speed;
                let m_flow = vec3<f32>(WIND_DIR.x, -0.08, WIND_DIR.y) * (t * m_speed);
                let cam_m = frame.camera_position - m_flow;
                let mp = cam_m + ray_dir * m_shell;
                let mcell = floor(mp / 3.2);
                let hm = hash33(mcell + vec3<f32>(31.0 + fj * 13.0, 7.0, 19.0));

                if hm.x > 0.36 {
                    let bob = 0.20 * sin(t * 2.0 + hm.y * 19.0 + mcell.x);
                    let mc = (mcell + vec3<f32>(0.24 + hm.x * 0.52, 0.24 + hm.y * 0.52, 0.24 + hm.z * 0.52)) * 3.2
                        + vec3<f32>(0.0, bob, 0.0);
                    let mproj = dot(mc - cam_m, ray_dir);
                    if mproj > 1.4 && mproj < scene_dist - 0.22 {
                        let perp = length((cam_m + ray_dir * mproj) - mc);
                        let m_rad = 0.029 + mproj * 0.0017;
                        let dot_mask = smoothstep(m_rad, m_rad * 0.18, perp);
                        let glint = 0.55 + 0.45 * sin(t * 3.1 + hm.z * 37.0);
                        let m_fade = (1.0 - fj * 0.20) * smoothstep(1.4, 3.0, mproj);
                        wind_accum += mote_base * dot_mask * glint * m_fade * 0.70;
                    }
                }
            }
        }

        col += wind_accum * wind_vis * (0.64 + 0.36 * (1.0 - clamp(luminance(col), 0.0, 1.0)));
    }

    return vec4<f32>(max(col, vec3<f32>(0.0)), 1.0);
}
