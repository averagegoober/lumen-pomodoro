struct Vertex {
    @builtin(position) pos: vec4f,
    @location(0) uv: vec2f,
}
@vertex fn vs(@builtin(vertex_index) i:u32)->Vertex {
    let uv = vec2f(f32((i<<1u)&2u), f32(i&2u));
    return Vertex(vec4f(uv * vec2f(2,-2)+vec2f(-1,1),0,1),uv);
}
@group(0) @binding(0) var field:texture_2d<f32>;
@group(0) @binding(1) var linear_sampler:sampler;
@group(0) @binding(2) var<uniform> data:array<vec4f,2>;

@fragment fn fs(v:Vertex)->@location(0) vec4f {
    let params=data[0];
    let rgb=data[1].rgb;
    let p=(v.uv-0.5)*params.xy;
    let q=abs(p)-params.xy*0.5+vec2f(32.);
    let d=length(max(q,vec2f(0.)))+min(max(q.x,q.y),0.)-24.;
    let n=normalize(sign(p)*max(q,vec2f(0.))+p*0.0001+vec2f(0.00001));
    let edge=exp(-abs(d)*0.11);
    let uv=v.uv-n*edge*0.092;
    let light=textureSample(field,linear_sampler,uv).rgb;
    let glint=pow(abs(dot(n,normalize(vec2f(-0.55,-0.84)))),6.);
    let rim=1.-smoothstep(0.25,1.15,abs(d+0.65));
    let sheen=pow(max(0.,1.-v.uv.y),5.)*0.058;
    let tint=mix(rgb*rgb*vec3f(.51,.45,.56),rgb*.42,params.z*.72);
    let col=vec3f(.043,.065,.121)+light.r*tint+light.g*mix(rgb.brg*.47,rgb*rgb*.5,.72)
        +light.b*rgb*.36+sheen+edge*(.038+.16*glint)+rim*(.18+.52*glint);
    let a=1.-smoothstep(-.55,.55,d);
    let shadow=.34*exp(-max(d,0.)*.42);
    return vec4f(col*.87*a,mix(shadow,.87,a));
}
