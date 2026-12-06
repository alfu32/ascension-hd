// Copyright (c) 2026 alfu32. All rights reserved. See LICENSE in the repository root.
// The cloud shell (HD-3b): the body's weather map seen from above, lit by its star: white on the
// day side, warm along a soft terminator, dim and dark on the night side. `#version` and the shared
// lookups (`clouds.glsl`) come before this text.
in vec3 bodyDir;
in vec3 worldPos;
in vec3 eyePos;
uniform sampler2D texture0;   // the body's weather map
uniform vec3 centre;          // the body's centre
uniform vec3 towardStar;      // unit vector toward its star's light
uniform vec3 starLocal;       // the same in the body's frame
uniform vec2 turn;            // the layer's turn: cosine, sine
uniform vec4 shape;           // x: opacity; y: threshold shift near `looked`; z: body radius, tiles
uniform vec3 looked;          // the point looked at, in the body's frame (for the shift)
out vec4 finalColor;

float mapAt(vec3 d) {
    return textureLod(texture0, hdCloudUv(d, turn), 0.0).r;
}

void main() {
    vec3 d = normalize(bodyDir);
    float near = 1.0 - smoothstep(50.0, 140.0, distance(d, looked) * shape.z);
    float shift = shape.y * near;
    float dens = hdCloudDensity(mapAt(d), shift);
    if (dens <= 0.003) discard;
    vec3 n = normalize(worldPos - centre);
    float l = dot(n, towardStar);
    float day = smoothstep(-0.14, 0.2, l);
    // A little relief: the map a step toward the star shades the cloud's far side.
    float lee = hdCloudDensity(mapAt(normalize(d + 0.012 * starLocal)), shift);
    float shade = 1.0 - 0.3 * max(lee - dens, 0.0) - 0.08 * dens;
    vec3 lit = vec3(0.96, 0.97, 1.0) * (0.45 + 0.55 * sqrt(max(l, 0.0))) * shade;
    lit *= mix(vec3(1.0, 0.7, 0.48), vec3(1.0), smoothstep(0.0, 0.28, l));
    // At night the clouds are dim shapes, a little darker than the night side under them.
    vec3 colour = mix(vec3(0.045, 0.05, 0.065), lit, day);
    float grazing = 1.0 - abs(dot(n, normalize(eyePos - worldPos)));
    float alpha = dens * (0.8 + 0.2 * dens) * (1.0 + 0.3 * grazing * grazing) * (0.45 + 0.55 * day);
    finalColor = vec4(colour, clamp(alpha, 0.0, 1.0) * shape.x);
}
