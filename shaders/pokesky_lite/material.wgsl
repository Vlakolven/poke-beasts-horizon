// PokeSky Lite — Cozy warm block-light glow, moonlit twilight bounce & sparkling water.
// Uses ONLY `lit_tint` (never reads `tint`/`shade`/`ao`), keeping terrain RAM & mesh load at 0% overhead!
override warm_lights: f32 = 0.55;
override water_shimmer: f32 = 0.60;

fn material(input: MaterialInput) -> Surface {
    var col = input.albedo.rgb * input.lit_tint;

    // 1) Warm cozy torch / lantern / campfire block lighting & glowing emissive blocks
    let block_l = input.light.x;
    let sky_l = input.light.y;
    if warm_lights > 0.001 {
        let torch = pow(block_l, 1.45) * warm_lights;
        // Shift torchlight softly toward cozy golden amber without crushing dark caves
        let warm_tint = mix(vec3<f32>(1.0), vec3<f32>(1.20, 0.98, 0.74), torch * 0.85);
        col *= warm_tint;
        col += input.albedo.rgb * vec3<f32>(0.18, 0.09, 0.025) * torch * block_l;

        // Gentle emissive boost on torches, lanterns, glowstone, lava & Healing Machine lights
        if input.emission > 0.05 {
            let em = input.emission * warm_lights;
            col += input.albedo.rgb * vec3<f32>(1.10, 0.92, 0.72) * (em * 0.38);
        }
    }

    // 2) Serene cool-silver moonlight fill outdoors at night (keeps night battles crisp!)
    let night = nightfall();
    if night > 0.01 && sky_l > 0.05 {
        let moon_fill = sky_l * sky_l * night * (1.0 - block_l * 0.75);
        col += input.albedo.rgb * vec3<f32>(0.028, 0.044, 0.088) * moon_fill;
    }

    // 3) Lightweight sparkling water shimmer (2 sin ops, 0 extra texture lookups!)
    if input.fluid == 1u && water_shimmer > 0.001 {
        let world_p = input.position + frame.camera_position;
        let t = frame.time * 1.4;
        let r1 = sin(world_p.x * 2.6 + world_p.z * 1.7 + t);
        let r2 = sin(world_p.z * 3.1 - world_p.x * 1.9 - t * 0.85);
        let ripple = normalize(vec3<f32>(r1 * 0.075, 1.0, r2 * 0.075));
        let view_dir = -input.position / max(length(input.position), 0.001);
        let light_dir = frame.light_direction / max(length(frame.light_direction), 0.001);
        let half_raw = view_dir + light_dir;
        let half_v = half_raw / max(length(half_raw), 0.001);
        let spec = pow(max(dot(ripple, half_v), 0.0), 42.0);
        let fresnel = pow(1.0 - max(dot(view_dir, input.normal), 0.0), 3.0);

        // Fresh crystalline turquoise tint + sun/moon glints
        let spec_col = mix(vec3<f32>(0.55, 0.72, 1.0), vec3<f32>(1.0, 0.90, 0.72), daylight());
        col = mix(col, col * vec3<f32>(0.84, 1.06, 1.14), 0.35 * water_shimmer);
        col += spec_col * (spec * 0.55 + fresnel * 0.10) * sky_l * water_shimmer * (1.0 - frame.rain * 0.65);
    }

    // 4) Rich lava glow
    if input.fluid == 2u {
        let pulse = 0.92 + 0.08 * sin(frame.time * 2.2 + input.position.x + input.position.z);
        col *= vec3<f32>(1.18, 0.94, 0.72) * pulse;
    }

    return Surface(vec4<f32>(max(col, vec3<f32>(0.0)), input.albedo.a));
}
