// Copyright (c) 2026 alfu32. All rights reserved. See LICENSE in the repository root.
// HD-4 in the game's model program (fragment stage), inserted before its `main`.
//
// The HD models carry two versions in their near mesh: the HD geometry (tag 2) and the
// community's (tag 1). The vertex stage gives each instance its fade from one to the other by
// the camera's distance (`hdFade`, 0 near: HD only); the two are cross-dissolved here with a
// screen-space pattern, so the switch does not pop. Every other model has tag 0.
//
// `hdSurface` gives every model a physically based look: a roughness, a metalness and a
// specular level for its material program, a highlight from the sun (normalised Blinn-Phong,
// where the game's own light says the sun reaches, fading out far away), metal a little darker
// in its diffuse light. Owner-coloured faces keep their colour: their highlight is weaker and
// broader.
flat in float hdFade;
flat in int hdLayer;
// `viewPosition` is the public model program's own uniform (declared there since public 0.196.0).

// A 4 by 4 ordered (Bayer) pattern in [0, 1), from the bits of the pixel position (no array:
// small cards spill indexed local arrays to memory).
float hdDither(vec2 pixel) {
    ivec2 c = ivec2(pixel) & 3;
    int x = c.x ^ c.y;
    int i = ((x & 1) << 3) | ((c.y & 1) << 2) | (x & 2) | ((c.y >> 1) & 1);
    return (float(i) + 0.5) / 16.0;
}

// Whether this fragment of a two-version model is left to the other version.
bool hdHidden() {
    if (hdLayer == 0) return false;
    float d = hdDither(gl_FragCoord.xy);
    return hdLayer == 2 ? d < hdFade : d >= hdFade;
}

vec3 hdSurface(vec3 albedo, vec3 light, vec3 n, vec3 world, int program, int team) {
    float rough = 0.8;
    float metal = 0.0;
    float spec = 0.04;
    if (program == 15) { rough = 0.45; metal = 0.6; spec = 0.4; }
    else if (program == 16) { rough = 0.92; spec = 0.025; }
    else if (program == 12) { rough = 0.68; spec = 0.035; }
    else if (program == 3 || program == 11) { rough = 0.76; spec = 0.035; }
    else if (program == 10) { rough = 0.84; spec = 0.03; }
    else if (program == 13) { rough = 0.48; spec = 0.05; }
    else if (program == 14) { rough = 0.95; spec = 0.015; }
    else if (program == 0) { rough = 0.55; spec = 0.04; }
    if (team == 1) { spec *= 0.4; metal *= 0.2; rough = max(rough, 0.62); }
    vec3 diffuse = albedo * light * (1.0 - 0.3 * metal);
    // Highlights fade out with distance, where models are a few pixels across.
    float reach = 1.0 - smoothstep(60.0, 90.0, distance(viewPosition, world));
    vec3 l = normalize(toSun);
    float ndl = dot(n, l);
    // How much of the sun's direct light the game let through here (shadow and daylight).
    float dl = daylight(world);
    if (reach <= 0.0 || ndl <= 0.02 || dl <= 0.02) return diffuse;
    float day = NIGHT_AMBIENT.g + (light.g - NIGHT_AMBIENT.g) / dl;
    float direct = clamp((day - DAY_AMBIENT) / (DIRECT * ndl), 0.0, 1.0) * dl * reach;
    if (direct <= 0.0) return diffuse;
    // Normalised Blinn-Phong with the shininess of the roughness (as GGX at its peak).
    vec3 v = normalize(viewPosition - world);
    vec3 h = normalize(l + v);
    float a2 = max(rough * rough * rough * rough, 0.002);
    float shine = 2.0 / a2 - 2.0;
    float D = (shine + 2.0) * 0.159 * pow(max(dot(n, h), 0.0), shine);
    vec3 f0 = mix(vec3(spec), albedo, metal);
    vec3 F = f0 + (1.0 - f0) * pow(1.0 - max(dot(v, h), 0.0), 5.0);
    vec3 specular = D * F * (0.25 * ndl) * DIRECT * direct;
    return diffuse + min(specular, vec3(1.5));
}
