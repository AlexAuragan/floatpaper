// Shared rigid transform and waterline clipping for native text sprites.
// No object geometry or glyph rendering here.
// offset: normalized waterline pivot; intensity: heave; rotation: max roll.
// Keep ocean_swell identical to sea.wgsl.
fn ocean_swell(x: f32,t: f32) -> f32 {
    return 0.019*sin(x*9.0-t*9.0)+0.009*sin(x*17.0+t*13.0+0.8)+0.004*sin(x*28.0-t*17.0);
}
fn effect(uv: vec2<f32>) -> vec4<f32> {
    let res=params.resolution;
    let aspect=res.x/res.y;
    let metric=vec2(aspect,1.0);
    let t=params.loop_phase*6.283185307;
    let pivot=params.offset*metric;
    let dx=0.028*sin(t*2.0);
    let bx=pivot.x-aspect*0.5+dx;
    let heave=ocean_swell(bx,t)*params.strength;
    let slope=(ocean_swell(bx+0.13,t)-ocean_swell(bx-0.13,t))/0.26;
    let max_roll=abs(params.rotation)*0.01745329252;
    let roll=clamp(atan(slope)*0.65,-max_roll,max_roll);
    let screen=uv*metric;
    let source_uv=(pivot+rotate_point(screen-pivot-vec2(dx,heave),-roll))/metric;
    // Sample unconditionally for implicit texture derivatives.
    let sprite=sample_source(clamp(source_uv,vec2(0.0),vec2(1.0)));
    let inside=all(source_uv>=vec2(0.0)) && all(source_uv<=vec2(1.0));
    let surface=params.offset.y+ocean_swell(screen.x-aspect*0.5+0.045,t+0.13);
    let aa=0.75/res.y;
    let visible=1.0-smoothstep(-aa,aa,uv.y-surface);
    return sprite*visible*select(0.0,1.0,inside);
}
