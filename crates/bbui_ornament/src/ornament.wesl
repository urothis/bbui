struct UiVertexOutput {
    @location(0) uv: vec2<f32>,
    @location(1) border_widths: vec4<f32>,
    @location(2) border_radius_x: vec4<f32>,
    @location(3) border_radius_y: vec4<f32>,
    @location(4) @interpolate(flat) size: vec2<f32>,
    @builtin(position) position: vec4<f32>,
}

@group(1) @binding(0) var<uniform> config: vec4<f32>;
@group(1) @binding(1) var<uniform> shape: vec4<f32>;
@group(1) @binding(2) var<uniform> motion: vec4<f32>;
@group(1) @binding(3) var<uniform> cursor: vec2<f32>;

struct Plan {
    sites: array<vec4<f32>,160>,
    stems: array<vec4<f32>,160>,
    centers: array<vec4<f32>,160>,
    corners: array<vec4<f32>,352>,
    counts: vec4<f32>,
}
@group(1) @binding(4) var<uniform> plan: Plan;

fn rotate_palette(col:vec3<f32>)->vec3<f32>{
    let axis_rgb=vec3<f32>(0.57735);
    let h=motion.y*6.283185;
    return max(col*cos(h)+cross(axis_rgb,col)*sin(h)+axis_rgb*dot(axis_rgb,col)*(1.0-cos(h)),vec3<f32>(0.0));
}

fn random(id: vec2<f32>) -> vec3<f32> {
    var a = fract(vec3<f32>(id.xyx)*vec3<f32>(0.1031,0.1030,0.0973)+fract(config.z*0.01317));
    a += dot(a,a.yzx+33.33);
    return fract((a.xxy+a.yzz)*a.zyx);
}

fn ink(d:f32, aa:f32)->f32 {
    return 1.0-smoothstep(-aa,aa,d);
}

fn segment(p:vec2<f32>,a:vec2<f32>,b:vec2<f32>)->f32 {
    let v=b-a;
    return length(p-a-v*clamp(dot(p-a,v)/max(dot(v,v),1e-16),0.0,1.0));
}

fn box_dist(p:vec2<f32>,b:vec2<f32>)->f32 {
    let q=abs(p)-b;
    return length(max(q,vec2<f32>(0.0)))+min(max(q.x,q.y),0.0);
}

// Drop cap with two counters, a straight spine and slab serifs.
fn initial(p:vec2<f32>)->f32 {
    let a=vec2<f32>(max(p.x-0.065,0.0),abs(p.y)-0.19);
    let bowl=max(length(a)-0.205,0.073-length(a));
    let stem=box_dist(p+vec2<f32>(0.17,0.0),vec2<f32>(0.074,0.396));
    let serif=box_dist(vec2<f32>(p.x+0.22,abs(p.y)-0.374),vec2<f32>(0.099,0.022));
    return min(min(stem,serif),max(bowl,-0.18-p.x));
}

struct Fit {
    profiles: array<vec4<f32>,160>,
    handles: array<vec4<f32>,352>,
    petals: array<vec4<u32>,480>,
}
struct Faces {
    attachments: array<vec4<u32>,88>,
    bounds: array<vec4<f32>,160>,
    ranges: array<vec4<u32>,160>,
    indices: array<vec4<u32>,352>,
}
@group(1) @binding(5) var<uniform> fit: Fit;
@group(1) @binding(6) var<uniform> faces: Faces;

fn cubic(a:vec2<f32>,b:vec2<f32>,c:vec2<f32>,d:vec2<f32>,u:f32)->vec2<f32>{
    let v=1.0-u;
    return v*v*v*a+3.0*u*v*(v*b+u*c)+u*u*u*d;
}

fn crossing(p:vec2<f32>,a:vec2<f32>,b:vec2<f32>)->bool{
    if (a.y>p.y)==(b.y>p.y){return false;}
    return p.x < a.x+(p.y-a.y)*(b.x-a.x)/(b.y-a.y);
}

fn vertex(i:u32)->vec2<f32>{
    return plan.corners[faces.indices[i/4u][i%4u]].xy;
}

// Signed distance to a pair of cubic margins with a shared base and tip.
fn blade(p:vec2<f32>,root:vec2<f32>,c1:vec2<f32>,c2:vec2<f32>,tip:vec2<f32>,s1:vec2<f32>,s2:vec2<f32>)->f32{
    var left=root;
    var right=root;
    var inside=false;
    var d=1.0;
    for(var k=1;k<=14;k++){
        let u=f32(k)/14.0;
        let a=cubic(root,c1+s1,c2+s2,tip,u);
        let b=cubic(root,c1-s1,c2-s2,tip,u);
        inside=inside!=crossing(p,left,a);
        inside=inside!=crossing(p,right,b);
        d=min(d,min(segment(p,left,a),segment(p,right,b)));
        left=a;
        right=b;
    }
    return select(d,-d,inside);
}

// Two shoulders and a separate rounded cap. A signed crossing count
// preserves the small notches where petals overlap.
fn petal_distance(p:vec2<f32>,base:vec2<f32>,d:vec2<f32>,e:vec2<f32>)->f32{
    let tip=base+d;
    let a=base+0.9*d+0.3*e;
    let b=a-0.6*e;
    var last=base;
    var hit=false;
    var distance0=1.0;
    for(var i=1;i<=24;i++){
        var pt=base;
        if i<=10 {
            pt=cubic(base,base+0.3*d+1.2*e,tip+e,a,f32(i)/10.0);
        } else if i<=14 {
            pt=cubic(a,tip+0.1*e,tip-0.1*e,b,f32(i-10)/4.0);
        } else {
            pt=cubic(b,tip-e,base+0.3*d-1.2*e,base,f32(i-14)/10.0);
        }
        hit=hit!=crossing(p,last,pt);
        distance0=min(distance0,segment(p,last,pt));
        last=pt;
    }
    return select(distance0,-distance0,hit);
}

// Coordinates within a fitted blade: x follows the curved midrib and y
// spans the available width on the indicated side. Keep the shape inside
// those margins so a lobe can reach around a bend in the supporting vine.
struct LeafFrame {
    root: vec2<f32>,
    tip: vec2<f32>,
    c1: vec2<f32>,
    c2: vec2<f32>,
    normal: vec2<f32>,
    widths: vec4<f32>,
}

fn leaf_point(f:LeafFrame,uv:vec2<f32>)->vec2<f32>{
    let s=select(f.widths.zw,f.widths.xy,uv.y>=0.0)*uv.y;
    return cubic(f.root,f.c1+f.normal*s.x,f.c2+f.normal*s.y,f.tip,uv.x);
}

// A swept leaflet with a raised ridge. Return signed edge and ridge distances.
fn pinna(p:vec2<f32>,a:vec2<f32>,b:vec2<f32>,width:f32,bow:f32)->vec2<f32>{
    let axis=b-a;
    let len=max(length(axis),1e-7);
    let dir=axis/len;
    let x=dot(p-a,dir);
    let t=clamp(x/len,0.0,1.0);
    let arc=4.0*t*(1.0-t);
    let y=dot(p-a,vec2<f32>(-dir.y,dir.x))-bow*arc;
    let radius=min(width,len*0.30)*arc*(1.35-0.70*t);
    return vec2<f32>(max(abs(y)-radius,max(-x,x-len)),y);
}

// Work in the fitted blade's coordinates so branches follow its curvature.
// Return stem distance, nearest leaflet distance and its signed ridge.
fn spray(p:vec2<f32>,f:LeafFrame,kind:i32,hand:f32,growth:f32,w:f32)->vec3<f32>{
    var stem=1.0;
    var blade0=vec2<f32>(1.0);
    var prev=f.root;
    let fern=kind==6;
    let curl=kind==7;
    let pairs=select(select(3,7,fern),2,curl);
    let scale=length(f.tip-f.root);
    for(var i=1;i<=10;i++){
        let u=f32(i)*0.1;
        let next=leaf_point(f,vec2<f32>(u,0.0));
        stem=min(stem,segment(p,prev,next)-w*(1.45-u));
        prev=next;
    }
    for(var i=0;i<2*pairs;i++){
        let side=hand*select(-1.0,1.0,i%2==0);
        let t=(f32(i/2)+0.28*f32(i%2))/f32(pairs);
        let u=0.085+0.72*t;
        let open=smoothstep(0.48*t,0.58+0.42*t,growth);
        if open<=0.0 {continue;}
        let a=leaf_point(f,vec2<f32>(u,0.0));
        if curl {
            // Wind each fork toward its own center, revealing the spiral by arc.
            var last=a;
            for(var j=1;j<=20;j++){
                let v=f32(j)*0.05*open;
                let angle=7.6*v;
                let radius=1.0-0.86*v;
                let uv=vec2<f32>(u+0.24*v+0.14*radius*sin(angle),
                    side*0.57*(1.0-radius*cos(angle)));
                let next=leaf_point(f,uv);
                stem=min(stem,segment(p,last,next)-w*(1.2-0.62*v));
                last=next;
            }
            stem=min(stem,length(p-last)-w*1.75*open);
        }else{
            let advance=select(0.32,0.21,fern)*(1.0-0.34*t);
            let b=leaf_point(f,vec2<f32>(u+advance*open,side*open));
            let width=scale*select(0.067,0.026,fern)*(1.0-0.38*t)*open;
            let start=mix(a,b,select(0.15,0.0,fern));
            stem=min(stem,segment(p,a,start)-w*0.74);
            let part=pinna(p,start,b,width,side*width*0.61);
            if part.x<blade0.x {blade0=part;}
        }
    }
    let terminal=pinna(p,leaf_point(f,vec2<f32>(0.72,0.0)),f.tip,
        scale*select(0.057,0.03,fern || curl)*growth,0.0);
    if terminal.x<blade0.x {blade0=terminal;}
    return vec3<f32>(stem,blade0);
}

// A curved raceme with a dominant terminal bloom and staggered side sprays.
// Sample the same axis for both the stem and all fork origins.
fn sweep(f:LeafFrame,u:f32,hand:f32)->vec2<f32>{
    return leaf_point(f,vec2<f32>(u,hand*0.56*sin(5.0*u)));
}

fn cluster(p:vec2<f32>,f:LeafFrame,hand:f32,growth:f32,w:f32,seed:f32)->vec3<f32>{
    let scale=length(f.tip-f.root);
    var stem=1.0;
    var petals=1.0;
    var eye=1.0;
    var last=f.root;
    for(var j=1;j<=16;j++){
        let u=0.75*f32(j)/16.0;
        let next=sweep(f,u,hand);
        stem=min(stem,segment(p,last,next)-w*(1.9-1.3*u));
        last=next;
    }
    for(var k=0;k<4;k++){
        let u=select(0.10+0.18*f32(k)+0.06*seed,0.75,k==3);
        let side=hand*select(-1.0,1.0,k==1);
        let root=sweep(f,u,hand);
        let grow=smoothstep(0.36*u,0.52+0.36*u,growth);
        let target0=leaf_point(f,vec2<f32>(u+0.20+0.06*seed,side*0.66));
        let head=select(mix(root,target0,grow),root,k==3);
        if k!=3 {
            let tangent=sweep(f,u+0.13,hand)-root;
            // Split the longer lateral at its sampled midpoint. The smaller
            // flower waits for the parent fork before opening.
            if k==1 && scale>0.095 {
                let fork=cubic(root,root+tangent*grow,mix(root,head,0.78),head,0.5);
                let small=mix(fork,leaf_point(f,vec2<f32>(u+0.08,side*0.78)),smoothstep(0.48,0.88,growth));
                stem=min(stem,segment(p,fork,small)-w*0.72);
                let size=scale*0.061*smoothstep(0.69,1.0,growth);
                let q=p-small;
                petals=min(petals,length(q)-size*(0.84+0.16*cos(5.0*atan2(q.y,q.x+1e-8))));
                eye=min(eye,length(q)-size*0.30);
            }
            var prev=root;
            for(var j=1;j<=8;j++){
                let next=cubic(root,root+tangent*grow,mix(root,head,0.78),head,f32(j)/8.0);
                stem=min(stem,segment(p,prev,next)-w*0.86);
                prev=next;
            }
        }
        let bloom=smoothstep(0.38+0.31*u,0.79+0.25*u,growth);
        if bloom>0.0 {
            let size=scale*select(0.061+0.017*f32(k),0.148,k==3)*bloom;
            let q=p-head;
            let angle=atan2(q.y,q.x+1e-8)+seed*6.28+f32(k);
            let rim=0.79+0.21*cos(select(5.0,7.0,k==3)*angle);
            petals=min(petals,length(q)-size*rim);
            eye=min(eye,length(q)-size*0.30);
        }
    }
    return vec3<f32>(stem,petals,eye);
}

fn margin(u:f32,side:f32,kind:i32,hand:f32)->vec2<f32>{
    let pi=3.14159265;
    if kind==1 {
        // Paired lateral lobes with a deep sinus before the long central tip.
        if u<0.34 {
            return cubic(vec2<f32>(0.0),vec2<f32>(0.20,1.0*side),
                vec2<f32>(0.38,side),vec2<f32>(0.61,side),u/0.34);
        }
        if u<0.54 {
            return cubic(vec2<f32>(0.61,side),vec2<f32>(0.53,0.80*side),
                vec2<f32>(0.31,0.47*side),vec2<f32>(0.30,0.30*side),(u-0.34)/0.20);
        }
        return cubic(vec2<f32>(0.30,0.30*side),vec2<f32>(0.64,0.67*side),
            vec2<f32>(0.88,0.35*side),vec2<f32>(1.0,0.0),(u-0.54)/0.46);
    }
    if kind==2 {
        let wave=0.5+0.5*cos(10.0*pi*u+side*0.9);
        return vec2<f32>(u,side*(1.0-0.36*wave*wave));
    }
    if kind==3 {
        // Sweep the outside margin around the tip, then return on the inside.
        let s=side*hand;
        let crest=vec2<f32>(0.60,0.64+0.31*s);
        let bend=vec2<f32>(0.84+0.09*s,0.0);
        let turn=vec2<f32>(0.55,-0.68-0.26*s);
        var hook=vec2<f32>(0.0);
        if u<0.4 {
            hook=cubic(vec2<f32>(0.0),vec2<f32>(0.23,0.28+0.27*s),vec2<f32>(0.38,crest.y),crest,u/0.4);
        }else if u<0.65 {
            hook=cubic(crest,vec2<f32>(bend.x,crest.y),vec2<f32>(bend.x,0.30),bend,(u-0.4)/0.25);
        }else if u<0.85 {
            hook=cubic(bend,vec2<f32>(bend.x,turn.y),vec2<f32>(0.68,turn.y),turn,(u-0.65)/0.2);
        }else{
            hook=cubic(turn,vec2<f32>(0.38-0.07*s,turn.y),vec2<f32>(0.42-0.05*s,-0.09),vec2<f32>(0.56,0.02),(u-0.85)/0.15);
        }
        return vec2<f32>(hook.x,hand*hook.y);
    }
    if kind==4 {
        // Fold the two margins toward a common off-axis point.
        if side*hand>0.0 {
            return cubic(vec2<f32>(0.0),vec2<f32>(0.40,hand),
                vec2<f32>(0.74,hand),vec2<f32>(0.95,0.5*hand),u);
        }
        return cubic(vec2<f32>(0.0),vec2<f32>(0.34,-hand),
            vec2<f32>(0.8,-hand),vec2<f32>(0.95,0.5*hand),u);
    }
    return vec2<f32>(u,side);
}

// x is signed distance to the perimeter, y distance to the central vein,
// z is the signed side of the crease, and w is longitudinal position.
fn leaf_distances(p:vec2<f32>,f:LeafFrame,kind:i32,hand:f32)->vec4<f32>{
    var l=f.root;
    var r=f.root;
    var mid=f.root;
    var hit=false;
    var edge=1.0;
    var vein=1.0;
    var crease=0.0;
    var phase=0.0;
    let steps=select(18,36,kind==1 || kind==2 || kind==3);
    for(var j=1;j<=steps;j++){
        let u=f32(j)/f32(steps);
        let a=leaf_point(f,margin(u,1.0,kind,hand));
        let b=leaf_point(f,margin(u,-1.0,kind,hand));
        hit=hit!=crossing(p,l,a);
        hit=hit!=crossing(p,r,b);
        edge=min(edge,min(segment(p,l,a),segment(p,r,b)));
        var at=leaf_point(f,vec2<f32>(u,hand*0.12));
        if kind==3 || kind==4 {at=mix(a,b,0.5-0.12*hand);}
        let d=segment(p,mid,at);
        if d<vein {
            vein=d;
            let dir=at-mid;
            crease=hand*dot(p-mid,vec2<f32>(-dir.y,dir.x))/max(length(dir),0.000001);
            phase=u;
        }
        l=a;
        r=b;
        mid=at;
    }
    return vec4<f32>(select(edge,-edge,hit),vein,crease,phase);
}

@fragment
fn fragment(input:UiVertexOutput)->@location(0) vec4<f32> {
    let uv=input.uv;
    let xy=(uv-0.5)*input.size/input.size.y;
    let mode=i32(config.x);
    let stage=i32(config.y);
    let circuit=mode==4;
    let t=motion.z;
    let hover=exp(-14.0*length((uv-cursor)*input.size/input.size.y));
    var bg=vec3<f32>(0.009,0.012,0.015);
    var metal=vec3<f32>(0.91,0.54,0.16);
    var tint=vec3<f32>(0.34,0.145,0.035);
    if mode==1 {
        bg=vec3<f32>(0.94,0.91,0.81);
        metal=vec3<f32>(0.006,0.04,0.23);
        tint=vec3<f32>(0.035,0.21,0.58);
    } else if mode==2 {
        bg=vec3<f32>(0.001,0.004,0.003);
        metal=vec3<f32>(0.99,0.61,0.24);
        tint=vec3<f32>(0.34,0.85,0.60);
    } else if mode==3 {
        bg=vec3<f32>(0.003,0.004,0.032);
        metal=vec3<f32>(0.23,0.96,1.0);
        tint=vec3<f32>(0.45,0.069,0.98);
    } else if circuit {
        bg=vec3<f32>(0.005,0.019,0.03);
        metal=vec3<f32>(1.0,0.35,0.055);
        tint=vec3<f32>(0.013,0.62,0.58);
    } else if mode==5 {
        bg=vec3<f32>(0.041,0.008,0.021);
        tint=vec3<f32>(0.88,0.088,0.115);
    }
    let palette=i32(motion.w);
    var paint=select(mix(tint,metal,0.38),vec3<f32>(0.94,0.18,0.09),mode==2);
    var highlight=mix(tint,metal,0.6);
    var gold=select(metal,vec3<f32>(1.0,0.65,0.22),mode==2);
    if palette==1 {
        bg=vec3<f32>(0.032,0.006,0.042);
        metal=vec3<f32>(0.98,0.60,0.26);
        tint=vec3<f32>(0.60,0.26,0.68);
        highlight=vec3<f32>(1.0,0.70,0.89);
        paint=vec3<f32>(1.0,0.24,0.34);
        gold=vec3<f32>(1.0,0.85,0.39);
    } else if palette==2 {
        bg=vec3<f32>(0.95,0.87,0.68);
        metal=vec3<f32>(0.18,0.066,0.019);
        tint=vec3<f32>(0.016,0.17,0.15);
        highlight=vec3<f32>(0.32,0.52,0.25);
        paint=vec3<f32>(0.81,0.063,0.016);
        gold=vec3<f32>(0.99,0.54,0.055);
    } else if palette==3 {
        bg=vec3<f32>(0.003,0.026,0.061);
        metal=vec3<f32>(0.43,0.82,0.95);
        tint=vec3<f32>(0.012,0.54,0.49);
        highlight=vec3<f32>(0.46,0.97,0.74);
        paint=vec3<f32>(0.48,0.32,1.0);
        gold=vec3<f32>(0.79,1.0,0.39);
    } else if palette==4 {
        bg=vec3<f32>(0.045,0.006,0.013);
        metal=vec3<f32>(1.0,0.66,0.27);
        tint=vec3<f32>(0.86,0.23,0.058);
        highlight=vec3<f32>(1.0,0.85,0.47);
        paint=vec3<f32>(1.0,0.55,0.40);
        gold=vec3<f32>(1.0,0.94,0.63);
    } else if palette==5 {
        bg=vec3<f32>(0.014,0.012,0.082);
        metal=vec3<f32>(0.69,0.79,1.0);
        tint=vec3<f32>(0.18,0.32,0.97);
        highlight=vec3<f32>(0.50,0.91,1.0);
        paint=vec3<f32>(0.98,0.29,0.60);
        gold=vec3<f32>(1.0,0.80,0.24);
    } else if palette==6 {
        bg=vec3<f32>(0.006,0.057,0.048);
        metal=vec3<f32>(0.85,0.70,0.31);
        tint=vec3<f32>(0.23,0.61,0.33);
        highlight=vec3<f32>(0.82,0.98,0.58);
        paint=vec3<f32>(1.0,0.77,0.29);
        gold=vec3<f32>(1.0,0.28,0.07);
    }
    let span0=vec2<f32>(plan.counts.z,1.0);
    let scale_px=min(input.size.x/span0.x,input.size.y);
    let px=1.0/scale_px;
    let w=px*motion.x*0.48;
    // A consistent inset lets the perimeter motifs finish inside the surface.
    let frame=select(0.012,0.0,circuit || mode==5);
    let p=(uv-0.5)*input.size*px/(1.0-2.0*frame)+0.5*span0;
    if any(p < vec2<f32>(0.0)) || any(p > span0) {return vec4<f32>(select(bg,rotate_palette(bg),stage>=3),1.0);}
    let clock=shape.w*(plan.counts.w+0.23);
    var id=0;
    var edge=1.0;
    // Relaxation breaks nearest-site ownership. Test the actual polygon.
    for(var i=0;i<i32(plan.counts.x);i++){
        let box=faces.bounds[i];
        if any(p<box.xy) || any(p>box.zw){continue;}
        let span=faces.ranges[i];
        var a=vertex(span.x+span.y-1u);
        var inside=false;
        var d=1.0;
        for(var j=0u;j<span.y;j++){
            let b=vertex(span.x+j);
            inside=inside!=crossing(p,a,b);
            d=min(d,segment(p,a,b));
            a=b;
        }
        if inside {id=i;edge=d;break;}
    }
    let first=dot(p-plan.sites[id].xy,p-plan.sites[id].xy);
    let rnd=random(vec2<f32>(f32(id),1.0));
    var col=bg;
    if stage<2 {
        if stage==1 {
            col=mix(bg,tint,0.12+0.48*rnd.x);
            col=mix(col,metal,ink(edge-w,px));
        }
        return vec4<f32>(mix(col,metal,ink(sqrt(first)-3.0*px,px)),1.0);
    }
    var vine=1.0;
    var twig=1.0;
    for(var i=0;i<i32(plan.counts.y);i++){
        let b=plan.corners[i];
        if i==i32(b.z){continue;}
        let a=plan.corners[i32(b.z)];
        let origin=a.xy;
        let dest=b.xy;
        let start=a.w;
        let finish=b.w;
        let handles=fit.handles[i];
        let bound=max(max(abs(origin-a.xy),abs(dest-a.xy)),max(abs(handles.xy-a.xy),abs(handles.zw-a.xy)));
        if clock<=start || any(abs(p-a.xy)>bound+0.023){continue;}
        let h=clamp((clock-start)/max(finish-start,0.00001),0.0,1.0);
        let curvature=select(min(1.0,shape.z*1.4),0.0,circuit);
        let flags=faces.attachments[i/4][i%4];
        if h>=0.5 && (flags & 1u)!=0u {
            let base=(origin+dest)*0.5;
            let knot=mix(base,cubic(origin,handles.xy,handles.zw,dest,0.5),curvature);
            twig=min(twig,segment(p,knot,base));
        }
        // Only bend the outer half of an unclaimed edge. Its attachment
        // midpoint and the tangents at the fork stay fixed.
        let span=dest-origin;
        let curl=vec2<f32>(-span.y,span.x)*min(0.20,0.016/max(length(span),0.00001))*curvature;
        let side=select(-1.0,1.0,i%2==0);
        var last=origin+select(vec2<f32>(0.0),curl*side,(flags & 2u)!=0u);
        for(var j=1;j<=20;j++){
            let u=min(f32(j)/20.0,h);
            let corner=mix(origin,dest,u);
            let curve=cubic(origin,handles.xy,handles.zw,dest,u);
            var point=mix(corner,curve,curvature);
            if (flags & 2u)!=0u {point+=curl*side*pow(max(1.0-2.0*u,0.0),2.0);}
            if (flags & 4u)!=0u {point-=curl*side*pow(max(2.0*u-1.0,0.0),2.0);}
            // Ease the radius into a fine point only on unclaimed ends.
            let chord=point-last;
            let along=clamp(dot(p-last,chord)/max(dot(chord,chord),1e-16),0.0,1.0);
            let phase=mix(f32(j-1)/20.0,u,along);
            var width=1.0;
            if !circuit && (flags & 2u)!=0u {width*=smoothstep(0.0,0.52,phase);}
            if !circuit && (flags & 4u)!=0u {width*=smoothstep(0.0,0.52,1.0-phase);}
            let trunk=select(smoothstep(2.0,12.0,f32(flags >> 3u)),0.0,circuit);
            vine=min(vine,segment(p,last,point)+(2.6-width*(2.6+2.45*trunk))*w);
            if u>=h{break;}
            last=point;
        }
    }
    let site=plan.sites[id];
    let stem=plan.stems[id];
    let center=plan.centers[id].xy;
    let role=faces.ranges[id].w & 3u;
    let style=faces.ranges[id].w >> 2u;
    let focal=id<max(1,i32(plan.counts.x)/40);
    let chosen=role!=0u && rnd.z<shape.x/select(0.42,0.22,focal);
    let flower=chosen || (rnd.z < (shape.x-0.42)/0.58);
    let closed=flower && (role==2u || faces.ranges[id].z<2u);
    let end=select(stem.zw,center,flower || circuit);
    let length0=max(length(end-stem.xy),0.00001);

    let reach=clamp((clock-site.w)/length0,0.0,1.0);
    let shine=pow(0.5+0.5*cos(xy.x*6.0-xy.y*3.0-t),12.0);
    let pulse=pow(0.5+0.5*cos(site.w*17.0-t*2.2),8.0);
    let light=select(0.84+0.16*rnd.y+shine*0.36+hover,1.0,mode==1 || palette==2);
    let wire=ink(vine-w*2.4,px);
    col=mix(bg,metal*light,max(wire,ink(twig-w,px)));
    col=mix(col,tint*light,ink(vine-w*1.32,px));
    let bud=select(stem.xy, mix(stem.xy,center,select(0.30,0.90,style!=0u)),flower);
    let stalk=select(end,bud,flower && !circuit && !closed);
    let progress=clamp((clock-site.w)/max(length(stalk-stem.xy),0.00001),0.0,1.0);
    // Bow the stalk toward the roomier shoulder. Sample the same cubic
    // for its growing head and the leaf that sprouts from it.
    let delta=stalk-stem.xy;
    let bend=vec2<f32>(-delta.y,delta.x)*select(-1.0,1.0,fit.profiles[id].x>fit.profiles[id].z)
        *min(0.43,site.z/length0)*shape.z;
    let c1=stem.xy+delta*0.28+bend;
    let c2=stem.xy+delta*0.74+bend*0.38;
    var sprout=segment(p,stem.xy,mix(stem.xy,stalk,progress));
    if flower && !circuit {
        var last=stem.xy;
        sprout=1.0;
        for(var j=1;j<=12;j++){
            let next=cubic(stem.xy,c1,c2,stalk,progress*f32(j)/12.0);
            sprout=min(sprout,segment(p,last,next));
            last=next;
        }
    }
    let neck=w*(1.0+0.9*exp(-length(p-stem.xy)*140.0));
    if reach>0.0 && (flower || circuit || stage==2){
        col=mix(col,metal*light,ink(sprout-neck,px));
    }
    if stage==2 {return vec4<f32>(col,1.0);}
    let r=length(p-center);
    let open=smoothstep(0.0,0.17,clock-site.w-length0*select(0.32,0.9,style!=0u || closed));
    let radius=max(0.00001,site.z*open*(0.94+hover*0.11));

    var mask=0.0;
    var connector=select(1.0,sprout-neck,flower && reach>0.0);
    if circuit {
        let dist=select(r-radius*0.29,box_dist(p-center,vec2<f32>(radius*0.55)),flower);
        mask=ink(dist,px)*open;
        col=mix(col,mix(bg,tint,0.12+pulse*0.48),mask);
        col=mix(col,metal*light,ink(min(abs(dist),abs(dist+radius*0.18))-w,px)*open);
    } else if closed && open>0.0 {
        let axis=(center-stem.xy)/length0;
        let normal=vec2<f32>(-axis.y,axis.x);
        let size=min(site.z*(0.44+0.30*rnd.x),length0*0.39)*open;
        let head=cubic(stem.xy,c1,c2,stalk,progress);
        let outline=select(metal*light,bg,mode==2 || palette!=0);
        let green=select(mix(tint,metal,0.26),tint,mode==2 || palette!=0)*light;
        let base=head-axis*size*1.45;
        // A short side leaf occupies the broader shoulder of long bud stalks.
        if length0>size*3.8 && length0>0.044 {
            let widths=fit.profiles[id];
            let side=select(-1.0,1.0,widths.x>widths.z);
            let width=min(length0*0.39,max(widths.x,widths.z)*0.62);
            let grow=smoothstep(0.24,0.94,reach);
            let root=cubic(stem.xy,c1,c2,stalk,0.18);
            let d=(normal*side*width+axis*length0*0.33)*grow;
            let e=vec2<f32>(-d.y,d.x)*0.24;
            let sd=blade(p,root,root+d*0.30,root+d*0.65,root+d,e,e*0.7);
            let m=ink(sd,px)*grow;
            col=mix(col,green,m);
            col=mix(col,outline,ink(abs(sd)-0.7*w,px)*grow);
            mask=max(mask,m);
        }
        if style==1u {
            // Three narrow petals fan out above a small calyx.
            for(var j=0;j<3;j++){
                let a=(f32(j)-1.0)*0.35;
                let d=(axis*cos(a)+normal*sin(a))*size*2.5;
                let e=vec2<f32>(-d.y,d.x)*0.145;
                let sd=petal_distance(p,base,d,e);
                let m=ink(sd,px)*open;
                mask=max(mask,m);
                col=mix(col,paint*light,m);
                col=mix(col,outline,ink(abs(sd)-0.8*w,px)*open);
            }
        } else {
            let q=p-head;
            let local=vec2<f32>(dot(q,axis),dot(q,normal));
            let sd=length(local*vec2<f32>(0.82,1.0))-size;
            let bud_mask=ink(sd,px)*open;
            mask=max(mask,bud_mask);
            col=mix(col,select(green,paint*light,style==2u),bud_mask);
            col=mix(col,outline,ink(abs(sd)-w,px)*open);
        }
        for(var j=0;j<2;j++){
            let side=select(-1.0,1.0,j==1);
            let tip=head+normal*side*size*0.96;
            let d=tip-base;
            let e=vec2<f32>(-d.y,d.x)*0.25;
            let sd=blade(p,base,base+d*0.3,base+d*0.7,tip,e,e*0.65);
            let m=ink(sd,px)*open;
            mask=max(mask,m);
            col=mix(col,green,m);
            col=mix(col,outline,ink(abs(sd)-0.66*w,px)*open);
        }
    } else if flower && open>0.0 {
        let outline=select(metal*light,bg,mode==2 || palette!=0);
        // Composite in the seeded draw order, with shorter front petals.
        for(var k=0;k<i32(faces.ranges[id].z);k++){
            let ray=unpack2x16snorm(fit.petals[id*3+k/4][k%4]);
            let bloom=smoothstep(0.0,1.0,(open-f32(k)*0.028)/(1.0-f32(k)*0.028));
            let d=ray*bloom*(select(0.96,1.0,focal)+hover*0.04);
            let cosine=clamp(dot(ray,center-stem.xy)/max(length(ray)*length0,0.000001),0.0,1.0);
            var width=length0*(0.20+0.10*cosine)*bloom;
            if style==1u {width=0.16*length(d);}
            if style==2u {width=0.40*length(d);}
            let e=vec2<f32>(-d.y,d.x)*min(0.40,width/max(length(d),0.00001))*select(1.0,0.7,mode==3);
            let sd=petal_distance(p,bud,d,e);
            let m=ink(sd,px)*bloom;
            mask=max(mask,m);
            let f=clamp(dot(p-bud,d)/max(dot(d,d),1e-10),0.0,1.0);
            let petal_color=mix(paint*0.57,mix(paint,metal,0.12),sqrt(f));
            col=mix(col,petal_color*(0.80+0.035*f32(k))*light,m);
            col=mix(col,outline,ink(abs(sd)-w,px)*bloom);
            // Fine petal ribs converge at the receptacle.
            let rib=segment(p,bud,bud+0.76*d);
            col=mix(col,outline,ink(rib-w*0.46,px)*m*0.47);
        }
        let ripen=smoothstep(0.42,1.0,open);
        let count=select(8,12,style!=0u);
        let spread=min(length0*select(0.4,0.3,style!=0u),site.z*0.67);

        for(var j=0;j<count;j++){
            let noise=random(vec2<f32>(f32(id)+8.0,f32(j)+3.0));
            let angle=6.283185*noise.x;
            let target0=center+vec2<f32>(cos(angle),sin(angle))*noise.y*spread;
            let pollen=mix(bud,target0,ripen);
            let filament=segment(p,bud,pollen);
            let dot_radius=min(spread*0.16,0.0038)*(0.70+0.5*noise.z)*ripen;
            col=mix(col,outline,ink(filament-w*0.53,px)*ripen);
            col=mix(col,outline,ink(length(p-pollen)-dot_radius-w*0.75,px)*ripen);
            col=mix(col,gold*light,ink(length(p-pollen)-dot_radius,px*0.72)*ripen);
        }
        col=mix(col,metal*light,ink(length(p-bud)-radius*0.09,px)*open);
    } else if !flower && reach>0.0 {
        let unfurl=smoothstep(0.0,0.135,clock-site.w);
        let root=stem.xy;
        let tip=mix(root,end,unfurl);
        let mid=mix(root,center,unfurl);
        let normal=vec2<f32>(root.y-end.y,end.x-root.x)/length0;
        let profile=fit.profiles[id]*unfurl*(0.93+hover*0.07);
        let frame0=LeafFrame(root,tip,mix(root,mid,0.62),mix(mid,tip,0.14),normal,profile);
        let beat=plan.centers[id].w;
        let hand=select(-1.0,1.0,select(rnd.y>0.5,beat>0.0,abs(beat)>0.15));
        let aspect=dot(fit.profiles[id],vec4<f32>(0.25))/length0;
        var kind=0;
        if length0>0.047 && aspect>0.20 {
            if rnd.x<0.26 && aspect>0.25 {kind=1;}
            else if rnd.x<0.43 {kind=2;}
            else if rnd.x<0.67 {kind=3;}
            else if rnd.x<0.90 {kind=4;}
        }
        // Sample independently of flower selection so dense blooms retain all three forms.
        let family=random(vec2<f32>(f32(id),31.0)).x;
        if length0>0.067 && aspect>0.23 && family<0.62 {
            kind=select(5,6,family>0.22);
            if family>0.39 && aspect>0.27 {kind=7;}
        }
        let cluster_seed=random(vec2<f32>(f32(id),72.0)).x;
        let clustered=length0>0.088 && aspect>0.32 && cluster_seed<shape.x*0.94;
        // Carry the petiole across both the polygon gutter and the vine rim.
        var previous=root;
        for(var j=1;j<=6;j++){
            let u=0.04*f32(j);
            let next=select(leaf_point(frame0,vec2<f32>(u,0.0)),sweep(frame0,u,hand),clustered);
            connector=min(connector,segment(p,previous,next)-w*(1.5-2.5*u));
            previous=next;
        }
        if clustered {
            let spray0=cluster(p,frame0,hand,unfurl,w,rnd.x);
            mask=ink(min(spray0.x,spray0.y),px)*unfurl;
            col=mix(col,metal*light,ink(spray0.x,px)*unfurl);
            col=mix(col,mix(paint,highlight,0.19)*light,ink(spray0.y,px));
            col=mix(col,bg,ink(abs(spray0.y)-0.46*w,px));
            col=mix(col,gold,ink(spray0.z,px));
        }else if kind>=5 {
            let spray0=spray(p,frame0,kind,hand,unfurl,w);
            let ridge=smoothstep(-px,px,spray0.z);
            let color=mix(tint*0.75,mix(tint,highlight,0.28),ridge);
            col=mix(col,metal*light,ink(spray0.x,px)*unfurl);
            col=mix(col,color*light,ink(spray0.y,px)*unfurl);
        }else{
            let shape_info=leaf_distances(p,frame0,kind,hand);
            mask=ink(shape_info.x,px)*unfurl;
            let leaf=select(mix(tint,metal,0.08),tint,mode==2 || palette!=0);
            let outline=select(metal*light,bg,mode==2 || palette!=0);
            let fold=smoothstep(-px,px,shape_info.z);
            let depth=select(0.17,0.44,kind==4 || kind==3);
            let shade=mix(leaf*(1.0-depth),mix(leaf,highlight,0.2),fold);
            col=mix(col,shade*light,mask);
            var vein=shape_info.y;
            if kind==1 {
                for(var j=0;j<2;j++){
                    let side=select(-1.0,1.0,j==1);
                    vein=min(vein,segment(p,leaf_point(frame0,vec2<f32>(0.11,0.0)),
                        leaf_point(frame0,vec2<f32>(0.54,side*0.90))));
                }
            }
            if kind==2 || (kind==0 && length0>0.10) {
                for(var j=1;j<=5;j++){
                    let u=f32(j)*0.17;
                    for(var h=0;h<2;h++){
                        let side=select(-1.0,1.0,h==1);
                        let a=leaf_point(frame0,vec2<f32>(u*0.75,hand*0.12));
                        let b=leaf_point(frame0,vec2<f32>(u+0.07,side*0.72));
                        vein=min(vein,segment(p,a,b)+0.21*w);
                    }
                }
            }
            if kind==4 {
                let base=leaf_point(frame0,vec2<f32>(0.26,0.0));
                let lip=leaf_point(frame0,vec2<f32>(0.86,hand*0.54));
                let turn=normal*hand*length0*0.14;
                let flap=blade(p,base,mix(base,lip,0.36)+turn*0.50,
                    mix(base,lip,0.76)+turn*0.16,lip,turn*0.68,turn*0.36);
                col=mix(col,mix(leaf,highlight,0.62)*light,mask*ink(flap,px));
                vein=min(vein,abs(flap));
            }
            let center_line=ink(vein-0.65*w,px)*mask*(1.0-smoothstep(0.80,1.0,shape_info.w));
            col=mix(col,outline,max(ink(abs(shape_info.x)-w,px)*unfurl,center_line));
        }
    }
    // Preserve a narrow gutter between neighboring silhouettes. Taper it
    // toward the attachment so the silhouette still meets its own stem.
    if !circuit {
        let gap=plan.centers[id].z*0.60*smoothstep(0.0,0.018,length(p-stem.xy));
        let keep=smoothstep(0.0,max(px,gap),edge);
        col=mix(bg,col,keep);
    }
    // The vine passes in front of the leaf bases with a contrasting rim.
    if !circuit {
        let join_mask=ink(min(twig-w,connector),px);
        col=mix(col,metal*light,join_mask*(1.0-mask));
        col=mix(col,bg,ink(vine-4.3*w,px)*(1.0-join_mask));
        col=mix(col,metal*light,ink(vine-2.0*w,px));
    }
    if (mode==3 || circuit) && palette!=2 {
        col+=(metal*exp(-r*85.0)*open+tint*exp(-vine*220.0))*(0.16+pulse+hover);
    }
    if stage==3 {
        col=mix(bg,select(tint,metal,flower),mask*0.76+wire*0.22);
        col=mix(col,metal,ink(edge-w,px)*0.6);
    }
    if mode==5 {
        let s=initial(xy);
        col=mix(bg,col+vec3<f32>(0.12,0.024,0.012),ink(s,px));
        col=mix(col,metal*light,ink(min(abs(s),abs(s-0.009))-w,px));
    }
    return vec4<f32>(rotate_palette(col),1.0);
}
