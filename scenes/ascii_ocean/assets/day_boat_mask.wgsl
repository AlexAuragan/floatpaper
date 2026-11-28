// Palette values are linear RGB. Day phase comes from the trusted clock.
fn daylight() -> f32 {
    let a=(params.day_phase-8.0/24.0)*6.283185307;
    return smoothstep(-0.12,0.32,sin(a));
}
fn golden_hour() -> f32 {
    let a=(params.day_phase-8.0/24.0)*6.283185307;
    return 1.0-smoothstep(0.02,0.34,abs(sin(a)));
}
fn sky_background(uv: vec2<f32>) -> vec3<f32> {
    let day=daylight();
    let warm=golden_hour();
    let dusk=step(0.5,fract(params.day_phase-8.0/24.0+0.25));
    let zenith=mix(vec3(0.0027,0.0056,0.0087),vec3(0.16,0.40,0.72),day);
    let horizon=mix(vec3(0.012,0.028,0.047),vec3(0.54,0.76,0.88),day);
    let amber=mix(vec3(0.94,0.49,0.17),vec3(0.86,0.24,0.12),dusk);
    let y=clamp(uv.y/0.43,0.0,1.0);
    let sky=mix(zenith,horizon,y);
    return mix(sky,amber,warm*pow(y,1.7)*0.82);
}

fn water_background() -> vec3<f32> {
    let day=daylight();
    let warm=golden_hour();
    let water=mix(vec3(0.0027,0.0056,0.0087),vec3(0.045,0.24,0.37),day);
    let water_bg=mix(water,vec3(0.20,0.115,0.075),warm*0.48);
    return water_bg;
}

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
    let background=select(sky_background(uv),water_background(),uv.y>=0.43);
    let alpha=sprite.a*visible*select(0.0,1.0,inside);
    return vec4(background*alpha,alpha);
}
