// Final reframing pass. Input is the centered, full-height portrait after
// pixel sorting. Zoom uniformly on wide screens; on tall screens the source
// portrait already covers the viewport and needs no zoom.
fn effect(uv: vec2<f32>) -> vec4<f32> {
    let portrait_aspect = 1500.0 / 1228.0;
    let screen_aspect = params.resolution.x / params.resolution.y;
    let zoom = max(1.0, screen_aspect / portrait_aspect);

    var q = vec2(0.5) + (uv - vec2(0.5)) / zoom;

    // Optional vertical crop alignment: -1 shows the top, 0 centers the
    // crop, +1 shows the bottom. No pixels outside the painting are needed.
    let margin = 0.5 * (1.0 - 1.0 / zoom);
    q.y += clamp(params.offset.y, -1.0, 1.0) * margin;

    if zoom > 1.0 {
        // Avoid blending the outermost portrait pixels with the transparent
        // area outside the original sprite when the crop meets its edge.
        let half_width = 0.5 / zoom;
        let inset = 1.0 / params.resolution.x;
        q.x = clamp(q.x, 0.5 - half_width + inset, 0.5 + half_width - inset);
    }
    return sample_source(q);
}
