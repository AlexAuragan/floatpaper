// Palette values are linear RGB. Day phase comes from the trusted clock.
fn daylight() -> f32 {
    let a=(params.day_phase-8.0/24.0)*6.283185307;
    return smoothstep(-0.12,0.32,sin(a));
}
fn golden_hour() -> f32 {
    let a=(params.day_phase-8.0/24.0)*6.283185307;
    return 1.0-smoothstep(0.02,0.34,abs(sin(a)));
}
fn effect(uv: vec2<f32>) -> vec4<f32> {
    return sample_source(uv)*(0.55*(1.0-daylight()));
}
