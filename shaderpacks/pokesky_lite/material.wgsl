// PokeSky Lite v2.0 — Stylized anime cel-shading, cozy warm lights, moonlit fill & sparkling water.
// Uses ONLY `lit_tint` (never reads `tint`/`shade`/`ao`/`face`), keeping terrain RAM at 0% overhead!
override cel_shading: f32 = 0.65;
override warm_lights: f32 = 0.55;
override water_shimmer: f32 = 0.65;

fn material(input: MaterialInput) -> Surface {
    // Export normal & foliage flag to post-process cel ink outlines on solid terrain
    if !input.translucent {
        let is_foliage = select(0.0, 1.0, input.material >= 1u && input.material <= 3u);
        set_surface(input.normal, 0.0, is_foliage);
    }

    let block_l = input.light.x;
    let sky_l = input.light.y;
    let light_dir = frame.light_direction / max(length(frame.light_direction), 0.0001);

    // 1) Stylized Cel-Shading on terrain lighting (keeps crisp pixel-art textures!)
    var lit = input.lit_tint;
    if cel_shading > 0.001 && input.fluid == 0u && input.emission < 0.5 {
        let l_lin = max(luminance(lit), 0.0001);
        let l_gam = pow(l_lin, 1.0 / 2.2);

        // Directional sun/moon normal bias outdoors so sunlit slopes pop into crisp cel tiers
        let ndotl = dot(input.normal, light_dir);
        let is_foliage = input.material >= 1u && input.material <= 3u;
        let dir_bias = select(ndotl * 0.12, 0.04, is_foliage) * sky_l * (1.0 - frame.rain * 0.55);
        let cel_gam = cel_ramp(max(l_gam + dir_bias, 0.0));
        let cel_lin = pow(max(cel_gam, 0.0), 2.2);

        let ratio = clamp(cel_lin / l_lin, 0.45, 1.55);
        var cel_lit = lit * ratio;

        // Subtle cool anime shadow hue on sun-shaded daytime faces (never fights torchlight!)
        let shadow_band = smoothstep(0.60, 0.22, cel_gam) * sky_l * daylight() * (1.0 - block_l * 0.85);
        cel_lit *= mix(vec3<f32>(1.0), vec3<f32>(0.84, 0.92, 1.14), shadow_band * 0.45);
        lit = mix(lit, cel_lit, cel_shading);
    }

    var col = input.albedo.rgb * lit;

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

    // 4) Stylized crystalline sparkling water (2 sin ops, 0 extra texture lookups!)
    if input.fluid == 1u && water_shimmer > 0.001 {
        let world_p = input.position + frame.camera_position;
        let t = frame.time * 1.45;
        let r1 = sin(world_p.x * 2.6 + world_p.z * 1.7 + t);
        let r2 = sin(world_p.z * 3.1 - world_p.x * 1.9 - t * 0.85);
        let ripple = normalize(vec3<f32>(r1 * 0.08, 1.0, r2 * 0.08));
        let view_dir = -input.position / max(length(input.position), 0.001);
        let half_raw = view_dir + light_dir;
        let half_v = half_raw / max(length(half_raw), 0.001);
        let spec_raw = pow(max(dot(ripple, half_v), 0.0), 38.0);
        // Subtle cel sparkle glint when cel_shading is on
        let spec = mix(spec_raw, smoothstep(0.18, 0.42, spec_raw) * 0.90, cel_shading * 0.55);
        let fresnel = pow(1.0 - max(dot(view_dir, input.normal), 0.0), 3.0);

        let spec_col = mix(vec3<f32>(0.56, 0.74, 1.0), vec3<f32>(1.0, 0.91, 0.74), daylight());
        col = mix(col, col * vec3<f32>(0.82, 1.08, 1.16), 0.36 * water_shimmer);
        col += spec_col * (spec * 0.58 + fresnel * 0.11) * sky_l * water_shimmer * (1.0 - frame.rain * 0.65);
    }

    // 5) Rich lava glow
    if input.fluid == 2u {
        let pulse = 0.92 + 0.08 * sin(frame.time * 2.2 + input.position.x + input.position.z);
        col *= vec3<f32>(1.18, 0.94, 0.72) * pulse;
    }

    return Surface(vec4<f32>(max(col, vec3<f32>(0.0)), input.albedo.a));
}
