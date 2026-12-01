#!/usr/bin/env glslangValidator

#version 300 es

void mainImage(out vec4 fragColor, in vec2 fragCoord) {
  vec2 uv = fragCoord / iResolution.xy;
  fragColor = vec4(fract(uv.x + float(iFrame) * 0.001), vec2(0.0), 1.0);
}
