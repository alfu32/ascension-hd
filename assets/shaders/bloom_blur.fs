#version 330
// Copyright (c) 2026 alfu32. All rights reserved. See LICENSE in the repository root.
// Bloom, blur (HD-2): one direction of a nine-pixel Gaussian, in five bilinear fetches.
in vec2 fragTexCoord;
in vec4 fragColor;
uniform sampler2D texture0;
uniform vec2 direction;    // one pixel along the blur, in texture coordinates
out vec4 finalColor;

void main() {
    vec3 sum = texture(texture0, fragTexCoord).rgb * 0.2270270270;
    vec2 near = direction * 1.3846153846;
    vec2 far = direction * 3.2307692308;
    sum += texture(texture0, fragTexCoord + near).rgb * 0.3162162162;
    sum += texture(texture0, fragTexCoord - near).rgb * 0.3162162162;
    sum += texture(texture0, fragTexCoord + far).rgb * 0.0702702703;
    sum += texture(texture0, fragTexCoord - far).rgb * 0.0702702703;
    finalColor = vec4(sum, 1.0);
}
