// Flat inset ribbon border, constant thickness in viewport-height units.
fn ribbon_linear(c: vec3<f32>) -> vec3<f32> {
    return select(c / 12.92, pow((c + vec3(0.055)) / 1.055, vec3(2.4)), c > vec3(0.04045));
}
fn effect(uv: vec2<f32>) -> vec4<f32> {
    let aspect=params.resolution.x/params.resolution.y;
    let p=vec2(uv.x*aspect,uv.y);
    let edge=min(min(p.x,aspect-p.x),min(p.y,1.0-p.y));
    let aa=1.0/params.resolution.y;
    let band=1.0-smoothstep(0.006,0.006+aa,abs(edge-0.027));
    let inner=1.0-smoothstep(0.0015,0.0015+aa,abs(edge-0.041));
    // Open the top/bottom ribbons where the territories collide.
    let gap=smoothstep(0.045,0.045+aa,abs(p.x-aspect*0.5));
    let alpha=max(band,inner*0.65)*gap;
    let color=mix(ribbon_linear(vec3(0.549,0.306,0.439)),ribbon_linear(vec3(0.573,0.471,0.659)),step(0.5,uv.x));
    return vec4(color*alpha,alpha);
}
