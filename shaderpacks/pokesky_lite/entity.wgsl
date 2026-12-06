// PokeSky Lite v2.0 — Stylized anime cel-shading & sunlit rim light for players, mobs & PokeBeasts!
override cel_shading: f32 = 0.65;
override warm_lights: f32 = 0.55;

fn entity(input: EntityInput) -> Surface {
    let base = input.albedo.rgb * input.tint.rgb * input.shade;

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

        // 1) Crisp 3-tier anime cel-shading + sunlit Fresnel rim highlight
        if cel_shading > 0.001 {
            let ndotl = dot(input.normal, light_dir);
            // Smooth-stepped anime shadow / midtone / bright highlight bands
            let band1 = smoothstep(-0.22, -0.04, ndotl);
            let band2 = smoothstep(0.32, 0.50, ndotl);
            let cel_factor = 0.72 + 0.24 * band1 + 0.16 * band2;

            // Cool anime shadow tint on the unlit side of mobs & PokeBeasts
            let shadow_tint = mix(vec3<f32>(0.84, 0.90, 1.12), vec3<f32>(1.0), band1);
            let cel_col = col * cel_factor * mix(vec3<f32>(1.0), shadow_tint, sky_l * 0.55);
            col = mix(col, cel_col, cel_shading);

            // Crisp sunlit / moonlit silhouette rim light
            let fresnel = 1.0 - abs(dot(view_dir, input.normal));
            let rim = smoothstep(0.56, 0.84, fresnel) * smoothstep(-0.18, 0.45, ndotl);
            let rim_tint = mix(vec3<f32>(0.50, 0.70, 1.0), vec3<f32>(1.0, 0.93, 0.76), daylight());
            col += flashed * rim_tint * rim * sky_l * cel_shading * (1.0 - frame.rain * 0.55) * 0.42;
        }

        // 2) Warm torchlight consistency with terrain
        if warm_lights > 0.001 {
            let torch = pow(block_l, 1.45) * warm_lights;
            col *= mix(vec3<f32>(1.0), vec3<f32>(1.18, 0.98, 0.76), torch * 0.80);
        }

        // 3) Subtle moonlit fill at night so dark mobs & PokeBeasts stay readable
        let night = nightfall();
        if night > 0.01 && sky_l > 0.05 {
            let moon_fill = sky_l * sky_l * night * (1.0 - block_l * 0.75);
            col += flashed * vec3<f32>(0.028, 0.044, 0.088) * moon_fill;
        }
    }

    return Surface(vec4<f32>(max(col, vec3<f32>(0.0)), input.albedo.a * input.tint.a));
}
