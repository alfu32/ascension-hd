// Copyright (c) 2026 alfu32. All rights reserved. See LICENSE in the repository root.
// HD-4 in the game's terrain program (fragment stage), inserted before `addSlot`.
//
// - Height-blended transitions: where tiles of two materials meet, each material's own relief
//   and a breakup pattern decide which shows, so grass, sand, snow and rock meet in ragged,
//   natural edges instead of a smear.
// - Rock where the ground is steep, in the tone of the ground round it.
// - Variation of brightness and, on vegetation, between dry and lush, so large areas do not
//   look flat; detail relief (normals through the game's own derivative bump).
// The ground keeps its colours: tiles read as the same terrain as in the community edition.
float hdWeightSum;
// The breakup pattern of the transitions, read once per pixel where the ground has detail (set
// in `main`).
float hdBreak;

// The share of slot `slot`, `w` of the ground here, whose material's relief is `h` (tiles).
float hdBlendWeight(float w, float h, int slot) {
    if (w > 0.996) return w;
    float n = abs(2.0 * fract(hdBreak + float(slot) * 0.381) - 1.0);
    float hb = clamp(0.5 + h * 6.0 + (n - 0.5) * 0.9, 0.15, 1.0);
    float hb2 = hb * hb;
    // Never quite zero, so the shares stay a clean average where every slot is low.
    return w * w * (0.002 + hb2 * hb2 * hb2);
}

void hdTerrain(inout vec3 albedo, inout float height, vec3 normal, float near, float px) {
    vec3 up = planet == 1 ? normalize(fragWorld) : vec3(0.0, 1.0, 0.0);
    float broad = valueNoise(fragWorld * 0.05);
    float mid = valueNoise(fragWorld * 0.33 + vec3(5.3, 1.1, 7.7));
    // Brightness in broad and middle patches.
    float v = (broad - 0.5) * 0.6 + (mid - 0.5) * 0.4;
    albedo *= 1.0 + v * 0.36;
    // Vegetation drifts between dry and lush; bare ground, sand and snow keep their hue.
    float green = clamp((albedo.g - max(albedo.r, albedo.b)) * 9.0, 0.0, 1.0);
    float dry = smoothstep(0.32, 0.72, broad * 0.7 + mid * 0.3);
    vec3 drift = mix(vec3(0.9, 1.05, 0.96), vec3(1.14, 1.0, 0.74), dry);
    albedo = mix(albedo, albedo * drift, green);
    float slope = 1.0 - max(dot(normal, up), 0.0);
    float rock = smoothstep(0.14, 0.3, slope + (mid - 0.5) * 0.12);
    if (rock > 0.002) {
        float grey = dot(albedo, vec3(0.3, 0.59, 0.11));
        vec3 a = mix(vec3(grey) * vec3(1.03, 0.98, 0.92), albedo, 0.3) * 0.92 + 0.045;
        vec3 b = a * 0.6;
        vec4 s = near > 0.002 ? stoneMaterial(fragWorld, a, b, 0.9, px) : vec4(mix(a, b, 0.4), 0.0);
        albedo = mix(albedo, s.rgb, rock);
        height = mix(height, s.a, rock * near);
    }
    if (near > 0.002) {
        // Detail relief: low swells, small bumps and a fine grain, fading out as they shrink.
        float fine = valueNoise(fragWorld * 1.4 + vec3(2.9, 8.3, 0.7));
        float r = (mid - 0.5) * 0.12 + (fine - 0.5) * 0.05 * keep(1.4, px);
        float f2 = keep(5.0, px);
        if (f2 > 0.0) r += (valueNoise(fragWorld * 5.0 + 1.7) - 0.5) * 0.018 * f2;
        height += r * near * (1.0 + rock);
    }
}
