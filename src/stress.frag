#version 330 core
// Original procedural fibre scene for Linea. No third-party shader code.
out vec4 color;
uniform vec2 u_size;
uniform float u_time;
uniform int u_samples;
uniform int u_extreme;
uniform int u_dynamic_camera;
uniform int u_background;
uniform int u_post_fx;
mat2 rot(float a){return mat2(cos(a),-sin(a),sin(a),cos(a));}
float random(vec2 p){return fract(sin(dot(p,vec2(127.1,311.7)))*43758.5453);}
float capsuleFur(vec3 p,float x){
    p.x-=x;
    vec3 q=p;q.y-=clamp(q.y,-.92,.92);
    float radial=length(q);
    float base=radial-.225;
    float angle=atan(q.z,q.x);
    vec2 grid=vec2(angle*26.,p.y*30.);
    vec2 cell=floor(grid);
    vec2 offset=fract(grid)-.5;
    float height=.045+.055*random(cell);
    float radius=mix(.012,.002,clamp((radial-.225)/height,0.,1.));
    // Narrow, individually varying radial fibres, with a solid core.
    vec2 tangent=offset*vec2(.225/26.,1./30.);
    float fibre=max(length(tangent)-radius,max(.22-radial,radial-.225-height));
    return min(base,fibre);
}
float scene(vec3 p){
    if(u_dynamic_camera!=0){p.xy=rot(sin(u_time*.27)*.11)*p.xy;p.xz=rot(sin(u_time*.2)*.24)*p.xz;}
    p.yz=rot(.32)*p.yz;p.xy=rot(-.35)*p.xy;
    return min(capsuleFur(p,-.43),capsuleFur(p,.43));
}
vec3 rayColor(vec2 pixel){
    vec2 uv=(pixel-.5*u_size)/u_size.y;
    vec3 ro=vec3(0.,0.,3.7),rd=normalize(vec3(uv*2.35,-3.));
    float t=0.;vec3 p=ro;bool hit=false;
    for(int i=0;i<192;i++){p=ro+rd*t;float d=scene(p);if(d<.00075){hit=true;break;}t+=max(d*.5,.00035);if(t>7.)break;}
    vec3 col=mix(vec3(.025,.04,.075),vec3(.055,.085,.14),clamp(uv.y+.5,0.,1.));
    if(u_background!=0){float tunnel=sin(14.*length(uv)+atan(uv.y,uv.x)*7.-u_time*.55);col+=vec3(.015,.035,.065)*pow(.5+.5*tunnel,4.);}
    if(hit){
        vec2 e=vec2(.001,0.);
        vec3 n=normalize(vec3(scene(p+e.xyy)-scene(p-e.xyy),scene(p+e.yxy)-scene(p-e.yxy),scene(p+e.yyx)-scene(p-e.yyx)));
        vec3 light=normalize(vec3(-.5,.7,1.));float l=max(dot(n,light),0.);
        float strands=.5+.5*sin(p.y*93.+sin(p.x*71.)+p.z*61.);
        vec3 base=mix(vec3(.055,.19,.52),vec3(.12,.6,.81),strands);
        float rim=pow(1.-max(dot(n,-rd),0.),3.);
        col=base*(.22+l*.8)+rim*vec3(.2,.48,.75);
    }
    return col;
}
void main(){
    // Procedural raymarching needs per-ray subpixel sampling as well as a
    // multisampled render target; raster MSAA alone cannot smooth an implicit surface.
    int count=max(1,u_samples)*(u_extreme!=0?2:1);
    vec3 sum=vec3(0.);
    for(int i=0;i<16;i++){
        if(i>=count)break;
        vec2 jitter=vec2(fract(float(i)*.61803398875),fract(float(i)*.41421356237))-.5;
        if(count==1)jitter=vec2(0.);
        sum+=rayColor(gl_FragCoord.xy+jitter);
    }
    vec3 result=pow(sum/float(count),vec3(.85));
    if(u_post_fx!=0){vec2 uv=gl_FragCoord.xy/u_size-.5;result*=1.-.55*dot(uv,uv);result=result/(result+vec3(.7))*1.4;}
    color=vec4(result,1.);
}
