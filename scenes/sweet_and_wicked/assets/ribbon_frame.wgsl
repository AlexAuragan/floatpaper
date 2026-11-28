// Flat inset ribbon border, constant thickness in viewport-height units.
fn ribbon_linear(c: vec3<f32>) -> vec3<f32> {
    return select(c / 12.92, pow((c + vec3(0.055)) / 1.055, vec3(2.4)), c > vec3(0.04045));
}
// Keep wicked_edge identical to worlds.wgsl: the fracture is a shared cut.
fn wicked_edge(y: f32, t: f32) -> f32 {
    let row = y * 8.0;
    let k = floor(row);
    let f = fract(row);
    let a = (hash(vec2(k, 7.0)) - 0.5) * 0.13 + 0.014*sin(t + k*1.7);
    let b = (hash(vec2(k+1.0, 7.0)) - 0.5) * 0.13 + 0.014*sin(t + (k+1.0)*1.7);
    // Matching angular teeth at the upper and lower ribbon joins.
    let inset = min(y,1.0-y);
    let tooth = 1.0-4.0*abs(fract((inset-0.021)/0.012)-0.5);
    let envelope = 1.0-smoothstep(0.045,0.070,inset);
    return mix(a,b,f) + 0.022*sin(t*2.0) + 0.009*tooth*envelope;
}
fn effect(uv: vec2<f32>) -> vec4<f32> {
    let aspect=params.resolution.x/params.resolution.y;
    let p=vec2(uv.x*aspect,uv.y);
    let edge=min(min(p.x,aspect-p.x),min(p.y,1.0-p.y));
    let aa=1.0/params.resolution.y;
    let band=1.0-smoothstep(0.006,0.006+aa,abs(edge-0.027));
    let inner=1.0-smoothstep(0.0015,0.0015+aa,abs(edge-0.041));
    // Split one continuous ribbon with complementary masks: no gap or overlap.
    let t=params.loop_phase*6.283185307;
    let d=(uv.x-0.5)*aspect-wicked_edge(uv.y,t);
    let side=smoothstep(-aa,aa,d);
    let alpha=max(band,inner*0.65);
    let color=mix(ribbon_linear(vec3(0.549,0.306,0.439)),ribbon_linear(vec3(0.573,0.471,0.659)),side);
    return vec4(color*alpha,alpha);
}
