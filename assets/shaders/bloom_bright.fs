#version 330
// Copyright (c) 2026 alfu32. All rights reserved. See LICENSE in the repository root.
// Bloom, first pass (HD-2): the bright parts of the finished picture at half its size. Each
// fragment averages the four source pixels it covers, so a tracer one pixel wide is never
// skipped, and keeps what is brighter than the threshold, with a soft knee.
in vec2 fragTexCoord;
in vec4 fragColor;
uniform sampler2D texture0;
uniform vec2 texel;        // one source pixel, in texture coordinates
uniform float threshold;   // brightest channel from which a pixel glows
uniform float knee;        // half the width of the soft start
out vec4 finalColor;

vec3 bright(vec2 at) {
    vec3 c = texture(texture0, at).rgb;
    float peak = max(c.r, max(c.g, c.b));
    return c * smoothstep(threshold - knee, threshold + knee, peak);
}

void main() {
    vec2 d = texel * 0.5;
    vec3 sum = bright(fragTexCoord + vec2(-d.x, -d.y)) + bright(fragTexCoord + vec2(d.x, -d.y))
             + bright(fragTexCoord + vec2(-d.x, d.y)) + bright(fragTexCoord + vec2(d.x, d.y));
    finalColor = vec4(sum * 0.25, 1.0);
}
