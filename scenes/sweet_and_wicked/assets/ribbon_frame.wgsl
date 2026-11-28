// Aspect-aware satin edge ribbons; transparent elsewhere.
fn effect(uv: vec2<f32>) -> vec4<f32> {
    let aspect = params.resolution.x/params.resolution.y;
    let x = uv.x*aspect;
    let y = uv.y;
    let t = params.loop_phase*6.283185307;
    let edge_x = min(x,aspect-x);
    let edge_y = min(y,1.0-y);
    let horizontal = edge_y < edge_x;
    let along = select(y,x,horizontal);
    let edge = min(edge_x,edge_y);
    let center = 0.021+0.008*sin(along*25.0+t*2.0)+0.004*sin(along*51.0-t);
    let across = (edge-center)/0.016;
    let coverage = 1.0-smoothstep(0.92,1.0,abs(across));
    let shade = 0.42+0.58*exp(-pow((across+0.30)*1.8,2.0));
    let fold = 0.82+0.18*cos(along*48.0+t*2.0);
    let base = mix(vec3(0.68,0.32,0.50),vec3(0.27,0.19,0.36),smoothstep(0.49,0.51,uv.x));
    let rgb = pow(base,vec3(2.2))*shade*fold;
    let trim = (1.0-smoothstep(0.06,0.13,abs(abs(across)-0.78)))*coverage;
    let shadow = (1.0-smoothstep(0.021,0.043,abs(edge-center)))*0.28;
    let alpha = coverage+shadow*(1.0-coverage);
    return vec4((rgb+vec3(0.10,0.05,0.09)*trim)*coverage,alpha);
}
