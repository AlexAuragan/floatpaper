// Dark oil-painting-colored matte on wider displays, with feathered side edges.
// The painting is 1500 x 1228, centered at full viewport height.
fn effect(uv: vec2<f32>) -> vec4<f32> {
    let aspect = params.resolution.x / params.resolution.y;
    let portrait_half = (1500.0 / 1228.0) / (2.0 * aspect);
    let p = (uv.x - 0.5) / portrait_half;
    let src = sample_source(uv);

    // Stay exactly faithful to the image away from its outer 4% (2% per side).
    if abs(p) <= 0.96 {
        return src;
    }

    // Sample a softly blurred strip just inside the canvas edge, then extend
    // its hue into a dark, unobtrusive matte rather than stretch the portrait.
    let side = select(-1.0, 1.0, p >= 0.0);
    let edge_x = clamp(0.5 + side * portrait_half * 0.94, 0.0, 1.0);
    var edge = vec3<f32>(0.0);
    for (var i = -8; i <= 8; i += 1) {
        let q = vec2(edge_x, clamp(uv.y + f32(i) * 0.028, 0.0, 1.0));
        edge += textureSampleLevel(source, source_sampler, q, 0.0).rgb / 17.0;
    }
    let distance = max(abs(p) - 0.96, 0.0);
    let falloff = exp(-distance * 6.0);
    let matte = mix(vec3(0.008, 0.006, 0.005), edge * 0.18, falloff);
    let blend = smoothstep(0.96, 1.0, abs(p));
    return vec4(mix(src.rgb, matte, blend), 1.0);
}
