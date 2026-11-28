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
    // SVG fire base (638,262), centered on (450,450), flame extends outward.
    let radial = normalize(vec2(1.0,-1.0));
    let tangent = vec2(-radial.y,radial.x);
    let fire = vec2(188.0,-188.0) + radial * 31.0;
    let q = p - fire;
    let h = dot(q,radial);
    let x = dot(q,tangent);
    let t = params.loop_phase * 6.283185307;
    let flicker = 0.83 + 0.10*sin(t*91.0) + 0.07*sin(t*157.0 + 0.6);
    let power = clamp(params.strength,0.0,1.0);
    // Preserve dark trees and terrain, with a warm pool around the fire.
    let illumination = exp(-dot(q,q)/(100.0*100.0))*flicker;
    let moon = 0.17 + 0.12*clamp(0.5 - screen.y/params.spacing,0.0,1.0);
    let warm = vec3(1.0,0.38,0.10);
    let fire_core = exp(-dot(q,q)/(28.0*28.0));
    var rgb = c.rgb * (moon + 0.8*illumination + 0.65*fire_core)
        + warm * c.a * illumination * 0.024 * power;
    var a = c.a;
    // Broad, soft halo without a sparse blur kernel.
    let halo = (exp(-dot(q,q)/(63.0*63.0))*0.10
              + exp(-dot(q,q)/(24.0*24.0))*0.15)*flicker*power;
    rgb = rgb*(1.0-halo)+warm*halo;
    a = a+halo*(1.0-a);
    // Soft smoke in the rotating local frame, rising outward from the flame.
    let rise = clamp(h/175.0,0.0,1.0);
    let sway = sin(rise*6.0+t*5.0)*16.0*rise + 20.0*rise*rise;
    let width = 8.0+rise*32.0;
    let shape = exp(-pow(abs(x-sway)/width,2.0));
    let n = camp_noise(vec2(x*0.055,h*0.045)-vec2(sin(t*13.0),cos(t*13.0))*0.6);
    let smoke = shape*smoothstep(10.0,38.0,h)*(1.0-smoothstep(100.0,175.0,h))
        *smoothstep(0.15,0.85,n)*0.19*power;
    let smoke_color = vec3(0.105,0.10,0.095)+warm*0.065*(1.0-rise);
    rgb = rgb*(1.0-smoke)+smoke_color*smoke;
    a = a+smoke*(1.0-a);
    // Independent looping ember paths; fade at birth and extinction.
    var sparks = 0.0;
    for (var i = 0; i < 14; i = i+1) {
        let id = f32(i);
        let age = fract(params.loop_phase*(73.0+floor(hash(vec2(id,13.0))*45.0))+hash(vec2(id,9.0)));
        let height = 12.0 + age*(45.0+hash(vec2(id,51.0))*95.0);
        let side = (hash(vec2(id,91.0))-0.5)*(12.0+age*65.0)+sin(age*6.0+id)*9.0*age;
        let d = length(vec2(x-side,h-height));
        let radius = 1.5+hash(vec2(id,44.0))*1.8;
        let life = smoothstep(0.0,0.08,age)*(1.0-smoothstep(0.45,1.0,age));
        sparks += (1.0-smoothstep(radius*0.3,radius,d))*life;
    }
    let ember = clamp(sparks*power,0.0,1.0);
    rgb = rgb*(1.0-ember)+vec3(1.0,0.54,0.16)*ember;
    a = a+ember*(1.0-a);
    return vec4(rgb,a);
}
