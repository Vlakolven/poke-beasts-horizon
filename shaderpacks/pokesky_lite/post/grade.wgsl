// PokeSky Lite v2.0 — Crisp golden-hour warmth, twilight coolness, vibrant cel-friendly contrast & subtle vignette.
override warmth: f32 = 0.35;
override saturation: f32 = 1.20;
override vignette: bool = true;

fn post(input: PostInput) -> vec4<f32> {
    var c = max(input.color.rgb, vec3<f32>(0.0));
    let clear = 1.0 - frame.rain * 0.65;

    // Warm golden tint during sunrise/sunset & midday, soft cool clarity at night
    let golden = warmth * mix(0.22, 1.0, sun_low()) * daylight() * clear;
    c *= mix(vec3<f32>(1.0), vec3<f32>(1.14, 1.01, 0.78), golden);

    let cool = warmth * 0.22 * nightfall() * clear;
    c *= mix(vec3<f32>(1.0), vec3<f32>(0.92, 0.97, 1.08), cool);

    // Gentle filmic shoulder + vibrant saturation in gamma space
    var g = pow(max(c, vec3<f32>(0.0)), vec3<f32>(1.0 / 2.2));
    g = g / (1.0 + 0.16 * g) * 1.16;
    g = mix(vec3<f32>(luminance(g)), g, saturation);
    c = pow(max(g, vec3<f32>(0.0)), vec3<f32>(2.2));

    if vignette {
        let aspect = frame.resolution.x / frame.resolution.y;
        let d = length((input.uv - 0.5) * vec2<f32>(aspect, 1.0)) / length(vec2<f32>(aspect, 1.0) * 0.5);
        c *= pow(1.0 - smoothstep(0.62, 1.14, d) * 0.20, 2.2);
    }

    return vec4<f32>(max(c, vec3<f32>(0.0)), 1.0);
}
