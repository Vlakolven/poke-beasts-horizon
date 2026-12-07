// Lightweight 4-tap PCF directional shadow sampler (only runs when real_shadows is enabled and frame.has_shadow != 0).
fn sample_light_shadow(cam_pos: vec3<f32>, geom_normal: vec3<f32>) -> f32 {
    if frame.has_shadow == 0u || frame.dimension != 0 {
        return 1.0;
    }
    let dist = length(cam_pos);
    let max_d = max(frame.shadow_distance * 0.94, 16.0);
    if dist >= max_d {
        return 1.0;
    }
    let light_dir = frame.light_direction / max(length(frame.light_direction), 0.0001);
    let texel_w = max(frame.shadow_center_texel, 0.08) * (1.0 + dist * 0.015);
    let biased = cam_pos + geom_normal * (texel_w * 0.85) + light_dir * (texel_w * 0.35);
    let sp = shadow_position(biased);
    if sp.x <= 0.004 || sp.x >= 0.996 || sp.y <= 0.004 || sp.y >= 0.996 || sp.z <= 0.0 || sp.z >= 1.0 {
        return 1.0;
    }
    let r = 1.25 / max(frame.shadow_resolution, 512.0);
    var vis = 0.0;
    vis += textureSampleCompareLevel(shadow_map, shadow_sampler, sp.xy + vec2<f32>(-r, -r), sp.z);
    vis += textureSampleCompareLevel(shadow_map, shadow_sampler, sp.xy + vec2<f32>(r, -r), sp.z);
    vis += textureSampleCompareLevel(shadow_map, shadow_sampler, sp.xy + vec2<f32>(-r, r), sp.z);
    vis += textureSampleCompareLevel(shadow_map, shadow_sampler, sp.xy + vec2<f32>(r, r), sp.z);
    vis *= 0.25;
    let fade = 1.0 - smoothstep(max_d * 0.72, max_d, dist);
    return mix(1.0, vis, fade);
}
