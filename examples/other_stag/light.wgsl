// The geometry, including the reflected animals, has already passed the
// Susuki depth test. Intersect each camera ray with the pond's world plane.
fn at_lift(p:vec2f,lift:f32)->vec2f {
    let v=vec2f(p.x-0.5*g.view.x,(p.y-0.5*g.view.y+lift)/g.view.z);
    return (g.cam.xy+vec2f(dot(v,g.cam.zw),dot(v,vec2f(-g.cam.w,g.cam.z))))/g.ground.y;
}
fn bank(w:vec2f)->f32{
    let front=smoothstep(-8.,158.,w.y);
    let rel=vec2f((w.x-132.+0.35*w.y)/(102.+204.*front), w.y/425.);
    return dot(rel,rel)+0.085*(vnoise(w,21.)-0.5)+0.022*(vnoise(w,4.)-0.5);
}
fn wave(w:vec2f, origin:f32,start:f32,rate:f32)->vec2f{
    let age=g.ground.w-start;
    if age<0. || age>188. {return vec2f(0.);}
    let d=distance(w,vec2f(origin,0.))-age*rate;
    let u=abs(d);
    let power=(1.-smoothstep(6.,188.,age))*(1.-smoothstep(7.,23.,u));
    return vec2f(sin(d*0.49)*power, (1.-smoothstep(0.6,2.4,min(u,abs(d+12.))))*power);
}
fn pool_wave(w:vec2f)->vec2f{
    let f=g.ground.w;
    let a=smoothstep(218.,584.,f);
    let at=vec2f(g.ground.x,-4.*sin(3.141593*a));
    let age=fract((f-218.)/72.);
    let trail=(1.-smoothstep(0.7,2.4,abs(distance(w,at)-9.-age*22.)))*0.31*(1.-age)*smoothstep(229.,254.,f);
    return wave(w,100.,218.,2.05)+wave(w,189.,588.,1.43)+wave(w,189.,825.,2.64)+vec2f(0.,trail);
}
fn floor_colour(p:vec2f)->vec3f{
    let w=at_lift(p,g.ground.z);
    let f=g.ground.w;
    let n=bank(w);
    let fleck=hash2(vec2i(floor(w)));
    if n>=1. {
        let clump=vnoise(w,47.)*0.6+vnoise(w,12.)*0.23+vnoise(w,3.)*0.17;
        let t=floor((clump+0.12*fleck)*7.)/7.;
        var col=mix(vec3f(12.,32.,49.),vec3f(87.,123.,70.),t);
        let path=1.-smoothstep(27.,116.,abs(w.y+0.17*(w.x-297.)+19.*sin(w.x*0.033))+clump*36.);
        col=mix(col,vec3f(49.,39.,49.)+vec3f(101.,72.,34.)*t,path*0.82);
        if fleck>0.94 { col+=vec3f(19.,23.,11.); }
        if n<1.10 {col=mix(vec3f(12.,26.,42.),col,0.45);}
        let d=length((w-g.ground2.xy-vec2f(26.,0.))*vec2f(0.011,0.026));
        let m=length((w-vec2f(589.,-111.))*vec2f(0.009,0.022));
        let root=length((w-vec2f(-34.,-49.))*vec2f(0.01,0.024));
        col*=0.42+0.58*smoothstep(0.54,1.14,min(d,min(root,m)));
        return col;
    }
    let hush=smoothstep(488.,668.,f);
    let wind=vec2f(0.21*f,0.061*f);
    let tint=vnoise(w+wind,60.)*0.17+vnoise(w+wind,15.)*0.07;
    let sky=0.21+0.49*(1.-smoothstep(-146.,200.,w.y))+tint-0.24*hush;
    var water=mix(vec3f(3.,16.,40.),vec3f(39.,132.,156.),sky*sky);
    let horizontal=vec2f(w.x*0.22,w.y)*0.57;
    let flicker=vnoise(horizontal+wind*0.12,1.3);
    if flicker>0.8 {water+=vec3f(16.,65.,71.)*(0.73-0.50*hush);}
    if flicker<0.16 {water*=0.87;}
    if n>0.85 {water*=0.71;}
    if n>0.972 && flicker>0.4 {water+=vec3f(41.,71.,56.);}
    return water;
}
fn gilded(p:vec2i)->f32{
    let tex=textureLoad(colour_tex,p,0).rgb*255.;
    return select(0.,1.,all(abs(tex-vec3f(255.,238.,142.))<vec3f(0.8)));
}
fn ember_halo(p:vec2i)->f32{
    var glow=0.;
    for(var k=0;k<4;k++){
        let dx=array<i32,4>(1,3,6,11)[k];
        let wt=array<f32,4>(0.062,0.051,0.031,0.018)[k];
        let a=vec2i(dx,0);let b=vec2i(0,dx);
        glow+=wt*(gilded(p+a)+gilded(p-a)+gilded(p+b)+gilded(p-b)+gilded(p+a+b)+gilded(p+a-b)+gilded(p-a-b)+gilded(p-a+b));
    }
    return glow;
}
fn shade(p:vec2f,colour:vec3f,info:vec2u)->vec3f{
    let i=vec2i(p);
    let f=g.ground.w;
    let w=at_lift(p,g.ground.z);
    let mirror=(info.y>>8u)>0u;
    let obj=(info.y&OBJECT)!=0u && !mirror;
    let magic=smoothstep(584.,750.,f);
    var col=colour;
    var q=i;
    var point=w;
    if !obj {
        let wet=bank(w)<1.;
        col=floor_colour(p);
        if wet {
            let wavefield=pool_wave(w);
            let wind=(sin(p.y*0.76+f*0.079)+0.60*sin(0.27*p.y-0.051*f))*0.88;
            q+=vec2i(round(vec2f(wind+wavefield.x*4.4,0.32*wind-wavefield.x*1.7)));
            let sample_info=info_at(q);
            if (sample_info.y>>8u)>0u {
                let t=textureLoad(colour_tex,q,0).rgb*255.;
                let lum=dot(t,vec3f(0.27,0.58,0.15))/255.;
                let reflected=t*vec3f(0.62,0.72,0.8)+vec3f(2.,21.,46.)+lum*vec3f(2.,23.,27.);
                let strength=0.42+0.42*smoothstep(22.,110.,t.x)-0.25*magic*smoothstep(50.,104.,(g.ground.z-f32(sample_info.x))/g.ground.y);
                col=mix(col,reflected,strength+0.048*wind);
                if gilded(q)>0.5 {col=vec3f(255.,185.,58.);}
            }
            col+=wavefield.y*mix(vec3f(120.,196.,204.),vec3f(247.,181.,87.),magic);
            let shine=magic*(1.-smoothstep(0.,143.,length((p-vec2f(g.view.x*0.5,g.view.y*0.71))*vec2f(0.44,1.))));
            col+=vec3f(39.,11.,1.)*shine*shine;
        }
    }else{
        point=at_lift(p,f32(info.x)-1.);
    }
    let depth=dot(g.ground2.zw-point,vec2f(g.cam.w,g.cam.z));
    let mist=1.-exp(-max(0.,depth-53.)*0.0024);
    let shadow=clamp(0.12+0.61*mist+0.27*magic,0.,0.87);
    let blue=vec3f(0.46,0.69,0.89);
    col=col*mix(vec3f(1.),blue,shadow)+shadow*vec3f(0.,4.,11.);
    let sky=mix(vec3f(34.,82.,110.),vec3f(121.,202.,198.),smoothstep(239.,1190.,depth));
    col=mix(col,sky,mist*0.90);
    // Filtered gaps in the canopy. Shaft orientation is locked to the grove.
    let z=(f32(info.x)-g.ground.z)/g.ground.y;
    let beam=point.x+0.15*point.y-select(0.,z*0.37,obj);
    let shafts=pow(vnoise(vec2f(beam+f*0.046,18.),62.),3.)+0.35*pow(vnoise(vec2f(beam,63.),13.),3.);
    col+=vec3f(65.,87.,57.)*shafts*(0.25+mist)*(1.-magic);
    if obj && f>565. {
        let d=distance(w,vec2f(189.,0.));
        col+=vec3f(65.,28.,4.)*magic*(1.-smoothstep(12.,108.,d));
    }
    let uv=p/g.view.xy-0.5;
    col*=1.-smoothstep(0.1,0.53,dot(uv,uv))*0.54;
    if gilded(i)>0.5 && obj {col=vec3f(255.,208.,74.);}
    col+=ember_halo(q)*vec3f(253.,107.,22.);
    if gilded(q)>0.5 && (info_at(q).y>>8u)>0u && bank(w)<1. {
        col=max(col,vec3f(255.,193.,63.));
    }
    return col;
}
