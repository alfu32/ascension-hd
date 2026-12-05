#version 330
// Copyright (c) 2026 alfu32. All rights reserved. See LICENSE in the repository root.
// Direct control (HD-6): the picture shaken by a hit or a blast nearby, and blurred away from
// where the unit heads at speed (aircraft and spaceships). The shaken picture is enlarged a
// little so no edge shows; the blur is light and grows toward the edges of the picture.
in vec2 fragTexCoord;
in vec4 fragColor;
uniform sampler2D texture0;
uniform vec2 shift;     // the shake, in texture coordinates
uniform float zoom;     // 1 or a little more: how much the shaken picture is enlarged
uniform vec2 centre;    // where the motion comes from, in texture coordinates
uniform float blur;     // the length of the blur, a share of the way to the centre
out vec4 finalColor;

const int TAPS = 8;

void main() {
    vec2 uv = (fragTexCoord - 0.5) / zoom + 0.5 + shift;
    if (blur <= 0.0) {
        finalColor = vec4(texture(texture0, uv).rgb, 1.0);
        return;
    }
    // Sampled toward the centre: still there (where the craft is), streaked farther out.
    vec2 toward = (centre - uv) * blur * smoothstep(0.08, 0.5, length(centre - uv));
    vec3 sum = vec3(0.0);
    for (int i = 0; i < TAPS; i++) {
        sum += texture(texture0, uv + toward * (float(i) / float(TAPS))).rgb;
    }
    finalColor = vec4(sum / float(TAPS), 1.0);
}
