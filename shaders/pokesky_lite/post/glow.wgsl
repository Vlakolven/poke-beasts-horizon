// PokeSky Lite — Ultra-fast 8-tap soft bloom tuned for Intel UHD Graphics (33% fewer taps than 12-tap).
override glow: f32 = 0.35;

fn bright(uv: vec2<f32>) -> vec3<f32> {
    let c = textureSampleLevel(previous, linear_sampler, uv, 0.0).rgb;
    let sky = select(1.0, 0.24, depth_at(uv) == 0.0);
    return c * smoothstep(0.62, 1.05, luminance(c)) * sky;
}

fn post(input: PostInput) -> vec4<f32> {
    if glow <= 0.001 {
        return input.color;
    }
    let step = frame.resolution.y / 720.0 / frame.resolution;
    var sum = vec3<f32>(0.0);
    for (var i = 0; i < 8; i++) {
        let angle = f32(i) * 0.7853982;
        let radius = select(2.8, 6.2, (i & 1) == 1);
        let offset = vec2<f32>(cos(angle), sin(angle)) * radius * step;
        sum += bright(input.uv + offset);
    }
    return vec4<f32>(input.color.rgb + sum * (glow * 0.16), 1.0);
}
