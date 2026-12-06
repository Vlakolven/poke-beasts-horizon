fn luminance(c: vec3<f32>) -> f32 {
    return dot(c, vec3<f32>(0.2126, 0.7152, 0.0722));
}

// 1 while the sun is above the horizon in the Overworld.
fn daylight() -> f32 {
    return select(0.0, smoothstep(-0.12, 0.14, frame.sun_direction.y), frame.dimension == 0);
}

// 1 at deep night in the Overworld.
fn nightfall() -> f32 {
    return select(0.0, smoothstep(0.08, -0.18, frame.sun_direction.y), frame.dimension == 0);
}

// 1 when the sun sits near the horizon (sunrise / sunset).
fn sun_low() -> f32 {
    return 1.0 - smoothstep(0.0, 0.38, abs(frame.sun_direction.y));
}
