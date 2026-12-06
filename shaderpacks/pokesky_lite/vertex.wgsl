// PokeSky Lite v2.0 — Gentle wind-swaying grass, flowers, crops & tree leaves.
// Never reads `tint`, `shade`, `ao`, or `face` (0% extra terrain RAM & instant load!).
override wave_strength: f32 = 0.75;

fn vertex(input: VertexInput) -> vec3<f32> {
    if wave_strength <= 0.001 || input.material == 0u {
        return input.position;
    }

    let wp = input.position + frame.camera_position;
    let t = frame.time;
    let rain_boost = 1.0 + frame.rain * 0.55 + frame.thunder * 0.35;
    // Travelling wind gusts moving along WIND_DIR across meadows & canopies
    let wind_phase = dot(wp.xz, WIND_DIR) * 0.38 - t * 2.15;
    let gust = 0.65 + 0.35 * sin(dot(wp.xz, WIND_DIR) * 0.11 - t * 0.65);

    // Ground plants & bottom half of tall plants (roots pinned at input.uv.y == 1.0)
    if input.material == 1u || input.material == 3u {
        let sky_open = 0.22 + 0.78 * input.light.y;
        let tip_raw = clamp(1.0 - input.uv.y, 0.0, 1.0);
        // Material 3 is top half of 2-block plants: seamlessly matches material 1 top (weight 1.0)
        let weight = select(tip_raw * tip_raw, 1.0 + 0.55 * tip_raw, input.material == 3u);

        let w1 = sin(wind_phase + wp.x * 0.45 + wp.z * 0.35);
        let w2 = sin(t * 3.4 + wp.x * 1.15 - wp.z * 0.95) * 0.32;
        let amp = (0.045 * wave_strength * rain_boost * gust * sky_open) * weight;

        let sway_xz = WIND_DIR * ((w1 + 0.28) * amp) + WIND_SIDE * (w2 * amp * 0.55);
        // Subtle natural arc dip so stretched blades don't look rubbery
        let dip_y = -abs(w1) * amp * 0.16;
        return input.position + vec3<f32>(sway_xz.x, dip_y, sway_xz.y);
    }

    // Tree leaves, hanging vines & lily pads (soft 3D canopy flutter)
    if input.material == 2u {
        let sky_open = smoothstep(0.12, 0.90, input.light.y);
        let flutter = 0.022 * wave_strength * rain_boost * gust * (0.20 + 0.80 * sky_open);
        let lx = sin(t * 1.95 + wp.x * 0.72 + wp.y * 0.55 + wp.z * 0.48);
        let ly = cos(t * 2.35 + wp.x * 0.48 - wp.y * 0.82 + wp.z * 0.64);
        let lz = sin(t * 1.65 - wp.x * 0.58 + wp.y * 0.44 + wp.z * 0.78);
        return input.position + vec3<f32>(lx * flutter, ly * flutter * 0.62, lz * flutter);
    }

    return input.position;
}
