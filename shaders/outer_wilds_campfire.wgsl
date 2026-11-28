// Campfire lighting and radially rising smoke, attached to the rotating planet.
// Scene contract: offset = normalized planet center, spacing = SVG quad height
// as a fraction of viewport height, rotation = initial clockwise angle, period
// = one planet revolution. Apply to the isolated planet layer (transparent).
fn camp_noise(p: vec2<f32>) -> f32 {
    let i = floor(p);
    let f = fract(p);
    let w = f*f*(vec2(3.0)-2.0*f);
    return mix(mix(hash(i),hash(i+vec2(1.0,0.0)),w.x),
               mix(hash(i+vec2(0.0,1.0)),hash(i+vec2(1.0,1.0)),w.x),w.y);
}
fn effect(uv: vec2<f32>) -> vec4<f32> {
    let c = sample_source(uv);
    let aspect = params.resolution.x / params.resolution.y;
    let theta = radians(params.rotation) + params.phase * 6.283185307;
    let screen = (uv - params.offset) * vec2(aspect, 1.0);
    let p = rotate_point(screen, -theta) / params.spacing * 990.0;
    // SVG fire base (638,262), centered on (450,450).
    let radial = normalize(vec2(1.0,-1.0));
    let tangent = vec2(-radial.y,radial.x);
    let q = p - vec2(188.0,-188.0);
    let h = dot(q,radial);
    let x = dot(q,tangent);
    let t = params.loop_phase * 6.283185307;
    let power = clamp(params.strength,0.0,1.0);
    let flicker = 0.83 + 0.10*sin(t*113.0) + 0.07*sin(t*211.0+0.6);
    let light_q = q - radial*12.0;
    let distance2 = dot(light_q,light_q);
    let illumination = exp(-distance2/(58.0*58.0))*flicker;
    let moon = 0.17 + 0.12*clamp(0.5-screen.y/params.spacing,0.0,1.0);
    let warm = vec3(1.0,0.32,0.075);
    // A black-to-transparent radial shadow, confined to the planet's own
    // coverage. The interior disappears into night while the surface rim
    // remains visible. Apply before firelight, so the fire can illuminate it.
    let interior = 1.0 - 0.94*(1.0-smoothstep(95.0,255.0,length(p)));
    var rgb = c.rgb * (moon*interior + 0.76*illumination)
        + warm*c.a*illumination*0.019*power;
    var a = c.a;
    // Avoid expensive smoke and spark calculations away from the campfire.
    // This branch contains no texture sampling or implicit derivatives.
    if abs(x) > 105.0 || h < -105.0 || h > 160.0 {
        return vec4(rgb,a);
    }
    let halo = (exp(-distance2/(37.0*37.0))*0.065
              + exp(-distance2/(15.0*15.0))*0.12)*flicker*power;
    rgb = rgb*(1.0-halo)+warm*halo;
    a = a+halo*(1.0-a);
    // Smoke behind the flame, rising radially out from the surface.
    let rise = clamp((h-20.0)/115.0,0.0,1.0);
    let sway = sin(rise*6.0+t*7.0)*11.0*rise+13.0*rise*rise;
    let width = 5.0+rise*22.0;
    let smoke_shape = exp(-pow(abs(x-sway)/width,2.0));
    let n = camp_noise(vec2(x*0.08,h*0.062)-vec2(sin(t*19.0),cos(t*19.0))*0.8);
    let smoke = smoke_shape*smoothstep(24.0,43.0,h)*(1.0-smoothstep(87.0,135.0,h))
        *smoothstep(0.18,0.85,n)*0.16*power;
    let smoke_color = vec3(0.075,0.072,0.070)+warm*0.035*(1.0-rise);
    rgb = rgb*(1.0-smoke)+smoke_color*smoke;
    a = a+smoke*(1.0-a);
    // Two irregular tapered tongues with a warm inner core. Periodic temporal
    // noise changes their silhouette instead of scaling a static flame image.
    let v = clamp(h/34.0,0.0,1.0);
    let gust = sin(t*337.0+v*4.0)*2.3+sin(t*193.0-v*6.0)*1.6;
    let bend = v*gust + v*v*3.0*sin(t*71.0);
    let height = 32.0+4.5*sin(t*239.0)+3.0*sin(t*401.0+1.0);
    let profile = max(0.0,1.0-h/height);
    let outer_width = 10.0*pow(profile,0.70);
    let tongue = sin(v*8.0+t*283.0)*1.6*v;
    let body = (1.0-smoothstep(max(0.0,outer_width-1.1),outer_width+1.1,abs(x-bend-tongue)))
        *smoothstep(-2.0,2.0,h)*(1.0-smoothstep(height-3.0,height,h));
    let side_h = height*0.70+3.5*sin(t*307.0);
    let side_width = 4.0*max(0.0,1.0-h/side_h);
    let side = (1.0-smoothstep(max(0.0,side_width-0.8),side_width+0.8,abs(x+5.0-v*2.0-bend)))
        *smoothstep(-1.0,3.0,h)*(1.0-smoothstep(side_h-3.0,side_h,h));
    let flame = clamp(max(body,side)*power,0.0,1.0);
    let core_width = 4.4*max(0.0,1.0-h/22.0);
    let core = (1.0-smoothstep(max(0.0,core_width-0.8),core_width+0.8,abs(x-bend*0.55)))
        *smoothstep(-1.0,2.0,h)*(1.0-smoothstep(18.0,23.0,h));
    let flame_color = mix(vec3(0.95,0.15,0.022),vec3(1.0,0.77,0.29),
        clamp(core+0.20*(1.0-v),0.0,1.0));
    rgb = rgb*(1.0-flame)+flame_color*flame;
    a = a+flame*(1.0-a);
    var sparks = 0.0;
    for (var i = 0; i < 9; i = i+1) {
        let id = f32(i);
        let age = fract(params.loop_phase*(85.0+floor(hash(vec2(id,13.0))*65.0))+hash(vec2(id,9.0)));
        let height = 10.0+age*(38.0+hash(vec2(id,51.0))*72.0);
        let side = (hash(vec2(id,91.0))-0.5)*(7.0+age*44.0)+sin(age*6.0+id)*5.0*age;
        let d = length(vec2(x-side,h-height));
        let radius = 0.9+hash(vec2(id,44.0))*1.2;
        let life = smoothstep(0.0,0.08,age)*(1.0-smoothstep(0.40,1.0,age));
        sparks += (1.0-smoothstep(radius*0.3,radius,d))*life;
    }
    let ember = clamp(sparks*power,0.0,1.0);
    rgb = rgb*(1.0-ember)+vec3(1.0,0.48,0.11)*ember;
    a = a+ember*(1.0-a);
    return vec4(rgb,a);
}
