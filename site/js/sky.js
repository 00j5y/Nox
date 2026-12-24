// The night behind the page: one soft pass at low resolution, one sharp pass, then the stars.
const HEAD = `#version 300 es
precision highp float;
precision highp int;
`;
const NOISE = `
float hash(vec2 p){p=fract(p*vec2(123.34,456.21));p+=dot(p,p+45.32);return fract(p.x*p.y);}
float noise(vec2 p){vec2 i=floor(p),f=fract(p);f=f*f*(3.-2.*f);
return mix(mix(hash(i),hash(i+vec2(1,0)),f.x),mix(hash(i+vec2(0,1)),hash(i+vec2(1,1)),f.x),f.y);}
float fbm(vec2 p){float a=.5,s=0.;for(int i=0;i<3;i++){s+=a*noise(p);p=p*2.03+vec2(17.1,9.2);a*=.5;}return s/.875;}
`;
const QUAD = HEAD + `void main(){vec2 p=vec2(gl_VertexID==1?3.:-1.,gl_VertexID==2?3.:-1.);gl_Position=vec4(p,0,1);}`;

const SOFT = HEAD + NOISE + `
uniform vec2 R;uniform float T,A,M;
uniform vec3 C1,C2,C3,B0,B1,GC;
uniform vec4 G; // light under the notch: x, y, radius, strength
uniform vec4 O; // light around the orb: x, y, radius, strength
uniform vec3 OC;
out vec4 o;
float blob(vec2 p,vec2 c,float r){float d=length(p-c)/r;return exp(-d*d*2.6);}
void main(){
  vec2 uv=gl_FragCoord.xy/R;float asp=R.x/R.y;vec2 p=vec2((uv.x-.5)*asp,uv.y);
  vec3 c=mix(B1,B0,smoothstep(0.,1.,uv.y));
  vec2 q=p*1.05;
  vec2 w=vec2(fbm(q+vec2(1.7,T*.035)),fbm(q+vec2(5.2-T*.028,1.3)));
  float f=fbm(q*1.25+w*1.9+vec2(T*.02,-T*.012));
  float wide=.55+.32*min(asp,2.);
  float body=.34+1.15*f*f;
  c+=C1*A*body*blob(p,vec2(.06*sin(T*.11),1.0),wide*.95);
  c+=C2*A*body*blob(p,vec2(-.46*asp+.07*sin(T*.09+1.),.16+.05*sin(T*.13)),wide*.9);
  c+=C3*A*body*blob(p,vec2(.47*asp+.06*sin(T*.1+2.),.26+.06*sin(T*.12+.7)),wide*.86);
  // slow curtains of light
  float s=fbm(vec2(p.x*1.9+w.x*1.7+T*.012,T*.045+w.y*.5));
  float line=.6+.2*(w.y-.5)+.1*sin(p.x*1.7+T*.07);
  float up=uv.y-line;
  float veil=smoothstep(.42,.86,s)*1.65/(exp(up*3.4)+exp(-up*9.));
  c+=mix(C2,C1,smoothstep(.3,.7,w.x))*veil*A*(.8+.9*M);
  // light that leaves the notch, light of the orb
  vec2 d=(gl_FragCoord.xy-G.xy)/G.z;c+=GC*G.w*exp(-dot(d,d)*2.4)*(.75+.5*f);
  d=(gl_FragCoord.xy-O.xy)/O.z;float l=length(d);c+=OC*O.w*(.55*exp(-l*l*1.1)+.45*exp(-l*2.2));
  c+=(hash(gl_FragCoord.xy+fract(T))-.5)/255.;
  o=vec4(c,1);
}`;

const SHARP = HEAD + NOISE + `
uniform sampler2D S;
uniform vec2 R;uniform float K,T;
uniform vec4 H; // night circle: x, y, radius, light of its edge
uniform float D; // 0 dusk, 1 dawn
uniform vec4 O; // orb: x, y, radius, opacity
uniform vec4 OP; // moon, sun, rim, notch cut
uniform vec3 L,OC;
uniform float P; // ring that leaves the orb, 0..1
uniform vec2 Q; // parallax
uniform float V; // darkness
out vec4 o;
float wave(float x,vec4 f,vec4 a){return a.x*sin(x*f.x+f.w)+a.y*sin(x*f.y+f.w*2.1)+a.z*sin(x*f.z+f.w*3.7);}
vec3 land(vec2 uv,float asp){
  float x=(uv.x-.5)*asp;float y=uv.y;
  vec3 top=mix(vec3(.13,.17,.44),vec3(.42,.58,.86),D),mid=mix(vec3(.47,.36,.76),vec3(.80,.78,.95),D);
  vec3 low=mix(vec3(.93,.50,.60),vec3(1.,.83,.76),D),hot=mix(vec3(1.,.70,.50),vec3(1.,.93,.80),D);
  float h=clamp((y-.34)/.66,0.,1.);
  vec3 c=mix(hot,low,smoothstep(0.,.2,h));c=mix(c,mid,smoothstep(.12,.55,h));c=mix(c,top,smoothstep(.45,1.,h));
  vec2 s=vec2(mix(.36,-.02,D)*min(asp,1.5),mix(.60,.47,D))+Q*.006;
  float d=length(vec2(x,y)-s);
  float r=mix(.088,.115,D);
  c+=mix(vec3(1.,.62,.40),vec3(1.,.86,.62),D)*(.42*exp(-d*4.2)+.24*exp(-d*d*30.));
  c=mix(c,mix(vec3(1.,.87,.62),vec3(1.,.97,.88),D)-vec3(.0,.10,.12)*smoothstep(s.y+r,s.y-r,y),smoothstep(1.4/R.y,-1.4/R.y,d-r));
  for(int i=0;i<4;i++){
    float k=float(i),par=(k+1.)*.5;
    float xx=x+Q.x*.012*par;
    float g=mix(.385,.05,k/3.)+Q.y*.004*par+wave(xx,vec4(1.7+k*.35,3.6-k*.4,6.1+k,1.3+k*1.9),vec4(.040,.020,.006,0.)*(1.+k*.22));
    vec3 a=mix(mix(vec3(.70,.38,.66),vec3(.20,.12,.36),k/3.),mix(vec3(.88,.68,.82),vec3(.27,.20,.47),k/3.),D);
    float under=g-y;
    vec3 b=a*mix(1.12,.62,smoothstep(0.,.34,under));
    b+=mix(vec3(.5,.2,.14),vec3(.42,.26,.16),D)*exp(-under*34.)*(.42-.1*k)*(.35+.65*exp(-abs(x-s.x)*1.6));
    c=mix(c,b,smoothstep(-.9/R.y,.9/R.y,under));
  }
  return c;
}
float box(vec2 p,vec2 b,float r){vec2 q=abs(p)-b+r;return length(max(q,0.))+min(max(q.x,q.y),0.)-r;}
float smax(float a,float b,float k){float h=max(k-abs(a-b),0.)/k;return max(a,b)+h*h*k*.25;}
void main(){
  vec2 f=gl_FragCoord.xy;vec2 uv=f/R;float asp=R.x/R.y;
  vec3 c=vec3(0);
  // the night is a circle that grows out of the notch
  vec2 d=f-H.xy;float r=length(d),a=atan(d.x,-d.y);
  float wob=(sin(a*5.+T*1.9)*.5+sin(a*9.-T*2.7+1.)*.3+sin(a*17.+T*3.3)*.12);
  float edge=H.z*(1.+.022*wob*H.w)-r;
  float px=1.2;
  float night=smoothstep(-px,px,edge);
  if(night>0.)c=texture(S,uv).rgb;
  if(night<1.){
    vec3 l=land(uv,asp);
    float near=-edge/(H.z*.16+30.*K);
    l=mix(l,l*vec3(.42,.30,.72),H.w*exp(-near*1.3));
    l+=vec3(.52,.40,1.)*H.w*(.75*exp(-near*7.)+.22*exp(-near*1.8));
    c=mix(l,c,night);
  }else c+=vec3(.30,.22,.62)*H.w*exp(-edge/(26.*K));
  // a ring when something happens
  if(P>0.&&P<1.){float q=length(f-O.xy)-O.z*(1.+P*2.4);c+=OC*exp(-abs(q)/(K*(1.+3.*P)))*pow(1.-P,1.6)*.8;}
  // the orb
  if(O.w>0.&&O.z>.5){
    vec2 p=(f-O.xy)/O.z;float aa=1.1/O.z;
    float disc=length(p)-1.;
    float cut=box(p-vec2(0.,1.13),vec2(.37,.35),.10);
    float s=smax(disc,-cut,.075);
    s=mix(disc,s,OP.w);float e_=min(s,.1);
    float z=sqrt(max(0.,1.-dot(p,p)));vec3 n=vec3(p,z);
    float lit=max(dot(n,L),0.);
    // black silver
    vec3 k=vec3(.012,.012,.022);
    float up=clamp(dot(p,normalize(L.xy+vec2(1e-4,2e-4)))*.5+.5,0.,1.);
    k+=vec3(.42,.42,.55)*pow(lit,2.2)*.34*smoothstep(-.1,1.,up);
    k+=vec3(.75,.75,.9)*exp(e_*24.)*pow(up,3.2)*.55;
    k+=vec3(.16,.16,.24)*exp(e_*9.)*(1.-up)*.35;
    k+=OC*exp(e_*7.)*.16;
    k+=vec3(1.)*exp(e_*110.)*pow(up,2.)*1.0*OP.w;
    if(OP.x>0.){ // moon
      vec2 m=p/(1.+.35*z)*2.1;
      float t=fbm(m*1.4+7.);float u=noise(m*5.+3.)*.40+noise(m*11.)*.24+noise(m*23.)*.20+noise(m*51.)*.16;
      float cr=0.;for(int i=0;i<3;i++){float q=float(i);vec2 g=m*(2.6+q*2.9)+q*7.3,h=floor(g);vec2 j=vec2(hash(h+q),hash(h+q+9.));float w=.12+.2*hash(h+q+3.);float e=length(fract(g)-.25-.5*j)/w;cr+=(smoothstep(1.25,1.,e)*smoothstep(.72,1.,e)*.55-smoothstep(1.,.5,e)*.30)*(1.-.24*q);}
      float sea=smoothstep(.42,.62,t);
      float al=mix(.95,.46,sea)*(.74+.44*u)*(1.+cr*.55);
      vec2 e=vec2(.02,0);
      float bump=(noise(m*5.+3.+e.xy*8.)-noise(m*5.+3.-e.xy*8.))*.7+(noise(m*13.+e.xy*20.)-noise(m*13.-e.xy*20.))*.35;
      float ph=dot(normalize(n+vec3(-bump*.35,0.,0.)),L);
      float day=smoothstep(-.03,.34,ph);
      vec3 mo=mix(vec3(.80,.77,.93),OC*1.05+.18,.34)*al*day*(.45+.6*max(ph,0.));
      mo+=vec3(.022,.02,.045)*(.5+u*.5);
      mo+=OC*exp(min(disc,.1)*16.)*.22;
      k=mix(k,mo,OP.x);
    }
    k=mix(k,mix(vec3(1.,.88,.60),vec3(1.,.74,.58),smoothstep(.6,-1.,p.y)),OP.y);
    float in_=smoothstep(aa,-aa,s);
    // light around it, stronger at the top
    float ha=max(s,0.);
    vec3 halo=mix(vec3(.86,.84,1.),OC,.55)*(.50*exp(-ha*22.)+.16*exp(-ha*5.))*mix(pow(up,2.4),1.,max(OP.z,OP.y))*OP.w;
    halo+=OC*OP.z*(.95*exp(-ha*16.)+.35*exp(-ha*3.4))*(.8+.2*sin(atan(p.y,p.x)*3.+T*.4)*sin(atan(p.y,p.x)*7.-T*.3));
    c+=halo*O.w*(1.-in_);
    c=mix(c,k,in_*O.w);
  }
  c*=1.-V;
  c+=(hash(f+fract(T)*91.)-.5)*1.4/255.;
  o=vec4(c,1);
}`;

const STAR_V = HEAD + `
uniform vec2 R;uniform float K,T;
uniform vec4 H,O;
uniform vec4 G;  // gather, zoom, light of the others, merge
uniform vec4 C;  // grid centre x, y, spacing, light of the twelve
uniform ivec2 N; // columns, rows
uniform vec3 A;  // sky stars: strength, drift x, drift y
uniform vec4 X;  // no star behind the words: left, bottom, right, top
uniform float Y;
out vec4 v;
float h1(float n){return fract(sin(n*127.1+3.7)*43758.5453);}
void main(){
  float id=float(gl_VertexID);
  float a=h1(id),b=h1(id+.31),c=h1(id+.57),e=h1(id+.83);
  float deep=.3+.7*c;
  vec2 sky=vec2(fract(a+A.y*deep),fract(b+A.z*deep))*(R+40.)-20.;
  int col=gl_VertexID%N.x,row=gl_VertexID/N.x;
  vec2 cell=vec2(float(col-N.x/2)+.5,float(row-N.y/2));
  bool nox=col>=N.x/2-2&&col<N.x/2+2&&row>=N.y/2-1&&row<=N.y/2+1;
  float late=clamp((G.x-e*.45)/.55,0.,1.);late=late*late*(3.-2.*late);
  vec2 grid=C.xy+cell*C.z*G.y;
  vec2 mid=(sky+C.xy)*.5;vec2 to=grid-sky;
  vec2 pos=mix(sky,grid,late)+vec2(-to.y,to.x)*.16*sin(late*3.14159)*(e-.3);
  if(nox)pos=mix(pos,C.xy,G.w);
  float rare=pow(c,26.);
  float tw=.62+.38*sin(T*(.6+1.9*b)+a*40.);
  float skyA=A.x*(rare*.95+.13*pow(c,3.))*tw;
  float skyS=(1.+2.3*rare)*K;
  float gridA=nox?C.w:G.z*(.34+.2*b);
  float gridS=min(C.z*.42,2.6*K)*(nox?mix(1.,min(G.y*.9,11.),step(1.2,G.y)):min(G.y,3.));
  float al=mix(skyA,gridA,late),si=mix(skyS,gridS,late);
  // no star outside the night or in front of the orb
  if(length(pos-H.xy)>H.z)al=0.;
  if(late<.5&&length(pos-O.xy)<O.z*1.02&&O.w>.4)al=0.;
  vec2 in1=smoothstep(X.xy-14.*K,X.xy+8.*K,pos)*smoothstep(X.zw+14.*K,X.zw-8.*K,pos);al*=1.-Y*in1.x*in1.y;
  vec2 q=pos/R*2.-1.;
  if(al<.012||abs(q.x)>1.1||abs(q.y)>1.1){gl_Position=vec4(3,3,0,1);gl_PointSize=1.;v=vec4(0);return;}
  gl_Position=vec4(q,0,1);
  gl_PointSize=max(si*2.4,2.);
  v=vec4(nox?mix(vec3(.9,.88,1.),vec3(.78,.70,1.),late):mix(vec3(.86,.86,1.),vec3(1.,.93,.88),b),al);
}`;
const STAR_F = HEAD + `in vec4 v;out vec4 o;void main(){vec2 p=gl_PointCoord*2.-1.;float d=length(p);
float a=v.a*(smoothstep(.62,.34,d)+.35*exp(-d*d*5.)*(1.-smoothstep(.7,1.,d)));o=vec4(v.rgb*a,0.);}`;

export class Sky {
  constructor(canvas) {
    const gl = canvas.getContext('webgl2', { alpha: false, antialias: false, depth: false, stencil: false, powerPreference: 'high-performance' });
    if (!gl) throw new Error('no webgl2');
    this.canvas = canvas; this.gl = gl; this.quality = 1; this.count = 0;
    this.half = !!gl.getExtension('EXT_color_buffer_float') || !!gl.getExtension('EXT_color_buffer_half_float');
    this.build();
  }
  build() {
    const gl = this.gl;
    const make = (v, f) => {
      const p = gl.createProgram();
      for (const [type, src] of [[gl.VERTEX_SHADER, v], [gl.FRAGMENT_SHADER, f]]) {
        const s = gl.createShader(type); gl.shaderSource(s, src); gl.compileShader(s); gl.attachShader(p, s);
        if (!gl.getShaderParameter(s, gl.COMPILE_STATUS) && !gl.isContextLost()) throw new Error(gl.getShaderInfoLog(s));
      }
      gl.linkProgram(p);
      const u = {}, n = gl.getProgramParameter(p, gl.ACTIVE_UNIFORMS);
      for (let i = 0; i < n; i++) { const a = gl.getActiveUniform(p, i); u[a.name] = { at: gl.getUniformLocation(p, a.name), type: a.type }; }
      return { p, u };
    };
    this.soft = make(QUAD, SOFT); this.sharp = make(QUAD, SHARP); this.stars = make(STAR_V, STAR_F);
    this.tex = gl.createTexture(); this.fbo = gl.createFramebuffer(); this.vao = gl.createVertexArray();
    gl.bindVertexArray(this.vao);
    gl.bindTexture(gl.TEXTURE_2D, this.tex);
    for (const [k, v] of [[gl.TEXTURE_MIN_FILTER, gl.LINEAR], [gl.TEXTURE_MAG_FILTER, gl.LINEAR], [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE]]) gl.texParameteri(gl.TEXTURE_2D, k, v);
    if (this.w) { const { w, h, dpr } = this; this.w = 0; this.resize(w, h, dpr); }
  }
  resize(w, h, dpr) {
    const k = dpr * this.quality, W = Math.round(w * k), H = Math.round(h * k);
    if (this.w === w && this.h === h && this.canvas.width === W && this.canvas.height === H) return;
    this.w = w; this.h = h; this.dpr = dpr; this.k = W / w;
    this.canvas.width = W; this.canvas.height = H;
    const gl = this.gl, s = Math.min(1, 460 / Math.max(w, h));
    this.lw = Math.max(2, Math.round(w * s)); this.lh = Math.max(2, Math.round(h * s));
    gl.bindTexture(gl.TEXTURE_2D, this.tex);
    if (this.half) gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA16F, this.lw, this.lh, 0, gl.RGBA, gl.HALF_FLOAT, null);
    else gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, this.lw, this.lh, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.fbo);
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, this.tex, 0);
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    this.fresh = true;
  }
  put(prog, values) {
    const gl = this.gl;
    gl.useProgram(prog.p);
    for (const k in values) {
      const u = prog.u[k]; if (!u) continue;
      const v = values[k];
      if (u.type === gl.FLOAT) gl.uniform1f(u.at, v);
      else if (u.type === gl.FLOAT_VEC2) gl.uniform2fv(u.at, v);
      else if (u.type === gl.FLOAT_VEC3) gl.uniform3fv(u.at, v);
      else if (u.type === gl.FLOAT_VEC4) gl.uniform4fv(u.at, v);
      else if (u.type === gl.INT_VEC2) gl.uniform2iv(u.at, v);
    }
  }
  // Every place and size in `s` is in CSS pixels, y down.
  render(s) {
    const gl = this.gl; if (gl.isContextLost()) return;
    const { k, w, h, lw, lh } = this, W = this.canvas.width, Hh = this.canvas.height, q = lw / w;
    const at = (v, z) => [v[0] * z, (h - v[1]) * z, v[2] * z, v[3]];
    const T = s.time % 3600;
    // The soft light moves slowly: every second picture is enough.
    if (this.fresh || (this.count++ & 1) === 0) {
      this.fresh = false;
      gl.bindFramebuffer(gl.FRAMEBUFFER, this.fbo); gl.viewport(0, 0, lw, lh); gl.disable(gl.BLEND);
      this.put(this.soft, { R: [lw, lh], T, A: s.aurora, M: s.level, C1: s.c1, C2: s.c2, C3: s.c3, B0: s.b0, B1: s.b1, G: at(s.glow, q), GC: s.glowColor, O: at([s.orb[0], s.orb[1], s.orb[2] * 2.3 + 30, s.orbLight], q), OC: s.orbColor });
      gl.drawArrays(gl.TRIANGLES, 0, 3);
      gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    }
    gl.viewport(0, 0, W, Hh); gl.disable(gl.BLEND);
    const H = at(s.hole, k), O = at(s.orb, k);
    this.put(this.sharp, { R: [W, Hh], K: k, T, H, D: s.dawn, O, OP: [s.moon, s.sun, s.rim, s.cut], L: s.light, OC: s.orbColor, P: s.ring, Q: s.tilt, V: s.dark });
    gl.drawArrays(gl.TRIANGLES, 0, 3);
    if (s.stars > 0 || s.gather > 0) {
      gl.enable(gl.BLEND); gl.blendFunc(gl.ONE, gl.ONE);
      const tall = h > w, cols = tall ? 64 : 128, rows = 8192 / cols;
      const gap = Math.min(w * .9 / cols, h * (tall ? .62 : .66) / rows);
      this.put(this.stars, { R: [W, Hh], K: k, T, H, O, G: [s.gather, s.zoom, s.others, s.merge], C: [s.grid[0] * k, (h - s.grid[1]) * k, gap * k, s.twelve], N: [cols, rows], A: [s.stars, s.drift[0], s.drift[1]], X: [s.words[0] * k, (h - s.words[3]) * k, s.words[2] * k, (h - s.words[1]) * k], Y: s.hush });
      gl.drawArrays(gl.POINTS, 0, s.gather > 0 ? 8192 : 2600);
    }
  }
}
