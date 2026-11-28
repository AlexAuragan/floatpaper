// Ambient night lighting for foreground occluders; no campfire light or particles.
fn effect(uv: vec2<f32>) -> vec4<f32> {
    let c = sample_source(uv);
    let aspect = params.resolution.x / params.resolution.y;
    let theta = radians(params.rotation) + params.phase * 6.283185307;
    let screen = (uv - params.offset) * vec2(aspect, 1.0);
    let p = rotate_point(screen, -theta) / params.spacing * 990.0;
    let moon = 0.17 + 0.12*clamp(0.5-screen.y/params.spacing,0.0,1.0);
    let interior = 1.0 - 0.94*(1.0-smoothstep(95.0,255.0,length(p)));
    return vec4(c.rgb * (moon * interior), c.a);
}
