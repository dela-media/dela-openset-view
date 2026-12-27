// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Felix Klein (dela-media) and contributors
// Picture output per camera: LUT, false color, zebra, peaking, magnifier. Runs entirely on the GPU.
import { t } from './i18n.js';
import { vlogToLin } from './lut.js';

const VS = `#version 300 es
in vec2 p; out vec2 uv; uniform vec3 zoom; uniform float flip;
void main(){ uv=vec2(p.x*.5+.5,.5-p.y*.5*flip); uv=(uv-.5)/zoom.x+zoom.yz; gl_Position=vec4(p,0.,1.); }`;

const FS = `#version 300 es
precision highp float; precision highp sampler3D;
in vec2 uv; out vec4 o;
uniform sampler2D img; uniform sampler3D lut; uniform vec4 lutInfo; uniform vec3 lutMin, lutMax;
uniform vec2 px; uniform float time;
uniform int fc; uniform bool zebra, peak, log_; uniform float zebraAt, peakAt;
float Y(vec3 c){ return dot(c,vec3(.2126,.7152,.0722)); }
float lin(float v){ return v<.181 ? (v-.125)/5.6 : pow(10.,(v-.598206)/.241514)-.00873; }
vec3 stops(float s){
  if(s<-5.5) return vec3(.10,.03,.18); if(s<-4.5) return vec3(.22,.12,.50); if(s<-3.5) return vec3(.10,.25,.75);
  if(s<-2.5) return vec3(.10,.50,.85); if(s<-1.5) return vec3(.10,.65,.65); if(s<-.5) return vec3(.12,.55,.28);
  if(s<.5) return vec3(.50); if(s<1.5) return vec3(.95,.62,.62); if(s<2.5) return vec3(.80,.85,.25);
  if(s<3.5) return vec3(1.,.80,.10); if(s<4.5) return vec3(1.,.50,.05); if(s<5.5) return vec3(.90,.18,.08); return vec3(1.);
}
vec3 ire(float v){
  if(v<.03) return vec3(.35,.10,.55); if(v<.10) return vec3(.10,.25,.80); if(v<.38) return vec3(v);
  if(v<.45) return vec3(.15,.62,.25); if(v<.52) return vec3(v); if(v<.60) return vec3(.95,.62,.62);
  if(v<.90) return vec3(v); if(v<.97) return vec3(1.,.80,.10); return vec3(.90,.18,.08);
}
void main(){
  vec3 raw=texture(img,uv).rgb, c=raw;
  if(lutInfo.x>.5){ vec3 q=clamp((raw-lutMin)/(lutMax-lutMin),0.,1.); c=texture(lut,q*lutInfo.y+lutInfo.z).rgb; }
  if(fc==1) c = log_ ? stops(log2(max(lin(Y(raw)),1e-5)/.18)) : ire(Y(raw));
  if(peak){
    float a=Y(texture(img,uv+px*vec2(-1,-1)).rgb), b=Y(texture(img,uv+px*vec2(0,-1)).rgb), d=Y(texture(img,uv+px*vec2(1,-1)).rgb),
          e=Y(texture(img,uv+px*vec2(-1,0)).rgb), f=Y(texture(img,uv+px*vec2(1,0)).rgb),
          g=Y(texture(img,uv+px*vec2(-1,1)).rgb), h=Y(texture(img,uv+px*vec2(0,1)).rgb), i=Y(texture(img,uv+px*vec2(1,1)).rgb);
    float s=length(vec2(d+2.*f+i-a-2.*e-g, g+2.*h+i-a-2.*b-d));
    c=mix(c,vec3(1.,.15,.12),smoothstep(peakAt,peakAt*1.35,s));
  }
  if(zebra && Y(raw)>=zebraAt && mod(gl_FragCoord.x+gl_FragCoord.y+time*24.,14.)<6.) c=vec3(0.);
  o=vec4(c,1.);
}`;

// Color scale for the legend, matching the shader
export const STOPS = [['−6', '#1a082e'], ['−5', '#381f80'], ['−4', '#1a40bf'], ['−3', '#1a80d9'], ['−2', '#1aa6a6'], ['−1', '#1f8c47'], ['0', '#808080'],
  ['+1', '#f29e9e'], ['+2', '#ccd940'], ['+3', '#ffcc1a'], ['+4', '#ff800d'], ['+5', '#e62e14'], ['+6', '#fff']];
export const IRE = [['<3', '#591a8c'], ['3–10', '#1a40cc'], ['38–45', '#269e40'], ['52–60', '#f29e9e'], ['90–97', '#ffcc1a'], ['>97', '#e62e14']];

export const SW = 320, SH = 180;

export class View {
  constructor(canvas) {
    this.canvas = canvas;
    const gl = this.gl = canvas.getContext('webgl2', { alpha: false, antialias: false, powerPreference: 'high-performance' });
    if (!gl) throw t('Graphics output (WebGL 2) is not available.');
    this.w = this.h = 0;
    this.init();
    canvas.addEventListener('webglcontextlost', e => e.preventDefault());
    canvas.addEventListener('webglcontextrestored', () => { this.init(); this.lutObj = undefined; this.w = 0; });
  }
  init() {
    const gl = this.gl, sh = (t, s) => { const x = gl.createShader(t); gl.shaderSource(x, s); gl.compileShader(x);
      if (!gl.getShaderParameter(x, gl.COMPILE_STATUS) && !gl.isContextLost()) throw gl.getShaderInfoLog(x); return x; };
    const p = this.prog = gl.createProgram();
    gl.attachShader(p, sh(gl.VERTEX_SHADER, VS)); gl.attachShader(p, sh(gl.FRAGMENT_SHADER, FS)); gl.linkProgram(p); gl.useProgram(p);
    this.u = {};
    for (let i = 0; i < gl.getProgramParameter(p, gl.ACTIVE_UNIFORMS); i++) { const n = gl.getActiveUniform(p, i).name; this.u[n] = gl.getUniformLocation(p, n); }
    gl.bindBuffer(gl.ARRAY_BUFFER, gl.createBuffer());
    gl.bufferData(gl.ARRAY_BUFFER, new Float32Array([-1, -1, 3, -1, -1, 3]), gl.STATIC_DRAW);
    const a = gl.getAttribLocation(p, 'p'); gl.enableVertexAttribArray(a); gl.vertexAttribPointer(a, 2, gl.FLOAT, false, 0, 0);
    this.img = gl.createTexture(); this.tex3 = gl.createTexture();
    gl.uniform1i(this.u.img, 0); gl.uniform1i(this.u.lut, 1);
    this.small = gl.createFramebuffer(); const tex = gl.createTexture();
    gl.activeTexture(gl.TEXTURE2); gl.bindTexture(gl.TEXTURE_2D, tex); gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, SW, SH, 0, gl.RGBA, gl.UNSIGNED_BYTE, null);
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.small); gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0, gl.TEXTURE_2D, tex, 0);
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    this.setLut(null, true);
    this.pixels = new Uint8Array(SW * SH * 4);
  }
  setFrame(bmp) {
    const gl = this.gl;
    gl.activeTexture(gl.TEXTURE0); gl.bindTexture(gl.TEXTURE_2D, this.img);
    if (bmp.width !== this.w || bmp.height !== this.h) {
      this.w = bmp.width; this.h = bmp.height;
      for (const [k, v] of [[gl.TEXTURE_MIN_FILTER, gl.LINEAR], [gl.TEXTURE_MAG_FILTER, gl.LINEAR], [gl.TEXTURE_WRAP_S, gl.CLAMP_TO_EDGE], [gl.TEXTURE_WRAP_T, gl.CLAMP_TO_EDGE]]) gl.texParameteri(gl.TEXTURE_2D, k, v);
    }
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, bmp);
  }
  setLut(l, force) {
    if (l === this.lutObj && !force) return;
    this.lutObj = l;
    const gl = this.gl, n = l?.size ?? 2;
    gl.activeTexture(gl.TEXTURE1); gl.bindTexture(gl.TEXTURE_3D, this.tex3);
    for (const k of [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER]) gl.texParameteri(gl.TEXTURE_3D, k, gl.LINEAR);
    for (const k of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T, gl.TEXTURE_WRAP_R]) gl.texParameteri(gl.TEXTURE_3D, k, gl.CLAMP_TO_EDGE);
    gl.pixelStorei(gl.UNPACK_ALIGNMENT, 1);
    gl.texImage3D(gl.TEXTURE_3D, 0, gl.RGB16F, n, n, n, 0, gl.RGB, gl.FLOAT, l?.data ?? new Float32Array(24));
    gl.pixelStorei(gl.UNPACK_ALIGNMENT, 4);
  }
  pass(s, over, flip, zoom) {
    const gl = this.gl, u = this.u, l = this.lutObj, n = l?.size ?? 2;
    gl.uniform1f(u.flip, flip); gl.uniform3f(u.zoom, ...zoom);
    gl.uniform4f(u.lutInfo, s.lut ? 1 : 0, (n - 1) / n, .5 / n, 0);
    gl.uniform3f(u.lutMin, ...(l?.min ?? [0, 0, 0])); gl.uniform3f(u.lutMax, ...(l?.max ?? [1, 1, 1]));
    gl.uniform2f(u.px, 1 / this.w, 1 / this.h); gl.uniform1f(u.time, performance.now() / 1000 % 1000);
    gl.uniform1i(u.log_, s.log ? 1 : 0); gl.uniform1i(u.fc, over && s.false ? 1 : 0);
    gl.uniform1i(u.zebra, over && s.zebra ? 1 : 0); gl.uniform1f(u.zebraAt, s.zebraAt);
    gl.uniform1i(u.peak, over && s.peak ? 1 : 0); gl.uniform1f(u.peakAt, s.peakAt);
    gl.drawArrays(gl.TRIANGLES, 0, 3);
  }
  draw(s, zoom) {
    if (!this.w) return;
    const gl = this.gl, c = this.canvas, k = Math.min(devicePixelRatio || 1, 2);
    const w = Math.max(1, Math.round(c.clientWidth * k)), h = Math.max(1, Math.round(c.clientHeight * k));
    if (c.width !== w || c.height !== h) { c.width = w; c.height = h; }
    gl.viewport(0, 0, w, h);
    this.pass(s, true, 1, zoom);
  }
  // Small picture without overlays for the scopes
  measure(s) {
    if (!this.w) return null;
    const gl = this.gl;
    gl.bindFramebuffer(gl.FRAMEBUFFER, this.small); gl.viewport(0, 0, SW, SH);
    this.pass({ ...s, lut: s.lut && s.post }, false, -1, [1, .5, .5]);
    gl.readPixels(0, 0, SW, SH, gl.RGBA, gl.UNSIGNED_BYTE, this.pixels);
    gl.bindFramebuffer(gl.FRAMEBUFFER, null);
    return this.pixels;
  }
}
export { vlogToLin };
