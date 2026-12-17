// A family of closed 3D curves around a deformable spine. All strands use
// the same phase; their depth, tilt, cross-section and highlight differ.
// Reuse the mesh and palette buffers. Only uniforms change during play.
const vertex = `#version 300 es
precision highp float;
layout(location=0) in vec4 strand;
uniform vec4 profile;
uniform vec4 signal;
uniform vec4 flow;
uniform vec3 dye[7];
uniform vec2 view;
uniform bool dust;
out vec4 color;
const float TAU=6.283185307;
float hash(float x){return fract(sin(x*127.1+311.7)*43758.545);}
void main(){
 float id=float(gl_VertexID);
 float t=TAU*(dust?strand.x:id/256.);
 float spin=flow.x;
 float beat=signal.x, low=signal.y, chord=signal.z, tick=signal.w;
 float a=t+profile.w+0.23*sin(spin*.37);
 float lift=profile.z;
 float v=(dust?strand.y:strand.x)*TAU;
 float crest=t-flow.y-0.48*sin(spin*.52);
 float pressure=cos(crest);
 float wave=beat*(1.85*pow(.5+.5*pressure,5.)-.37-.24*cos(crest*2.));
 float harmonic=cos(3.*a+lift-.62*spin+flow.z);
 float ripple=sin(2.*a+.68*spin-lift);
 float radial=profile.x*(1.+.083*harmonic+.062*ripple)
   +63.*wave + low*(45.*sin(2.*a+lift+spin*.8)-28.*cos(a-spin*.23))
   +chord*26.*sin(3.*a+.37*spin) + flow.w*16.*sin(4.*a-spin);
 float warp=1.07*sin(2.*a-.6+lift+.24*spin)+.44*sin(3.*a+spin*.42);
 float twist=v+.22*spin+warp*(.48+.58*chord)+1.18*wave
   +.53*low*cos(a+spin*.41)+.56*flow.z;
 float f1=cos(twist);
 float f2=sin(twist);
 float fat=.91+.19*strand.z;
 float fold=.73*cos(2.*a-.6+lift+.29*spin)+.32*ripple;
 float spread=(1.+.32*chord+.29*wave+.09*tick*cos(6.*a))
   *(1.+.17*sin(spin*.51+v));
 float section=104.*fat*spread*(fold*f1+.81*ripple*f2)+22.*harmonic*cos(2.*v+1.8);
 float r=radial+section+8.*sin(v*2.+2.*t+spin*.36)*sin(2.*t);
 float z=profile.y*(.11+.11*chord)*cos(3.*a+.65+lift+spin*.34)
   +(58.+36.*chord)*f1*sin(a+.7)+56.*f2-20.*harmonic*f1
   +.41*low*section+flow.z*52.*cos(a-lift)+41.*wave*sin(t+.4);
 float x=cos(t)*r+43.*f2*sin(t)+25.*f1;
 float y=sin(t)*r;
 float el=profile.y/profile.x+.065*sin(spin*.28)+.08*low*cos(t-.49*spin);
 float pitch=el*y+sqrt(max(.15,1.-el*el))*z;
 float depth=el*z-.78*y;
 float azimuth=.09+.065*sin(lift+.34*spin)+.075*chord*sin(.74*spin);
 vec2 world=mat2(cos(azimuth),-sin(azimuth),sin(azimuth),cos(azimuth))*vec2(x,pitch);
 world*=1.+depth*.00016;
 // Curve the outermost rays back towards the composition before they
 // reach the title or the transport on a short screen.
 float edge=max(0.,abs(world.y)-310.);
 world.y=sign(world.y)*(min(310.,abs(world.y))+118.*edge/(118.+edge));
 float lum=.079+.094*strand.y;
 if(dust) {
    float distance=pow(strand.z,3.)*(50.+55.*tick+31.*beat+44.*flow.w);
    world+=distance*vec2(cos(41.*v+t),sin(19.*v-t));
    lum=(.12+.25*strand.w)*(.61+.49*tick+.41*wave+.37*chord);
    gl_PointSize=(.96+2.13*strand.w*strand.w+1.20*tick)*view.x;
 }else{
    gl_PointSize=1.;
    world+=(vec2(hash(strand.w+id),hash(strand.y-id))-.5)*.52;
 }
 gl_Position=vec4(world*vec2(1./1600.,-1./952.)*2.,0.,1.);
 float u=clamp(.5+.00066*world.x-.00039*world.y+.075*sin(spin*.24+v)
   +.068*wave+.047*flow.z+.02*chord,.0,.999)*6.;
 int k=int(floor(u));
 vec3 tint=mix(dye[k],dye[k+1],fract(u));
 float brightness=lum*view.y*(.88+.00043*depth)*(.95+.57*wave+.115*tick+.12*flow.w);
 color=vec4(tint,1.)*brightness;
}`
const fragment = `#version 300 es
precision mediump float;
in vec4 color;
uniform bool dust;
out vec4 pixel;
void main(){
  float opacity=1.;
  if(dust)opacity=1.-smoothstep(.17,.5,length(gl_PointCoord-.5));
  pixel=color*opacity;
}`
function shader(gl, type, source) {
  const stage = gl.createShader(type)
  gl.shaderSource(stage, source)
  gl.compileShader(stage)
  if (!gl.getShaderParameter(stage, gl.COMPILE_STATUS)) throw Error(gl.getShaderInfoLog(stage))
  return stage
}
const lines = 340,
  specks = 21000
export function filaments(gl) {
  const program = gl.createProgram()
  for (const stage of [
    shader(gl, gl.VERTEX_SHADER, vertex),
    shader(gl, gl.FRAGMENT_SHADER, fragment),
  ]) {
    gl.attachShader(program, stage)
    gl.deleteShader(stage)
  }
  gl.linkProgram(program)
  if (!gl.getProgramParameter(program, gl.LINK_STATUS)) throw Error(gl.getProgramInfoLog(program))
  gl.useProgram(program)
  let seed = 17941
  const random = () => (seed = (Math.imul(seed, 1664525) + 1013904223) >>> 0) / 4294967296
  const points = Float32Array.from({ length: 4 * (lines + specks) }, random)
  gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer())
  gl.bufferData(gl.ARRAY_BUFFER, points, gl.STATIC_DRAW)
  gl.enableVertexAttribArray(0)
  const slot = (name) => gl.getUniformLocation(program, name)
  const signal = slot('signal'),
    flow = slot('flow'),
    profile = slot('profile'),
    dye = slot('dye'),
    dust = slot('dust'),
    view = slot('view')
  gl.enable(gl.BLEND)
  gl.blendFunc(gl.ONE, gl.ONE)
  gl.clearColor(0, 0, 0, 0)
  return (shape, palette, v) => {
    const unit = gl.drawingBufferWidth / 1600
    gl.viewport(0, 0, gl.drawingBufferWidth, gl.drawingBufferHeight)
    gl.clear(gl.COLOR_BUFFER_BIT)
    gl.uniform4fv(profile, shape)
    gl.uniform4fv(signal, v, 0, 4)
    gl.uniform4fv(flow, v, 4, 4)
    gl.uniform2f(view, Math.min(1.45, unit), Math.max(0.45, unit))
    gl.uniform3fv(dye, palette)
    gl.uniform1i(dust, 0)
    gl.vertexAttribPointer(0, 4, gl.FLOAT, false, 16, 0)
    gl.vertexAttribDivisor(0, 1)
    gl.drawArraysInstanced(gl.LINE_STRIP, 0, 257, lines)
    gl.uniform1i(dust, 1)
    gl.vertexAttribPointer(0, 4, gl.FLOAT, false, 16, 16 * lines)
    gl.vertexAttribDivisor(0, 0)
    gl.drawArrays(gl.POINTS, 0, specks)
  }
}
