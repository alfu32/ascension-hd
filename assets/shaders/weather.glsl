// Copyright (c) 2026 alfu32. All rights reserved. See LICENSE in the repository root.
// Weather and fog in the game's own programs (HD-3): terrain, sea, features, models, grass and
// stains. Inserted before the game's `main`, after the constants the HD program writes
// (`HD_SNOW_SUMMER`, `HD_SNOW_SWING`, and with the map `HD_CLOUD_MAP` and `clouds.glsl`); the
// program's `main` becomes `hdMain`, and a new `main` runs it, then passes the colour through
// `hdWeather`.
//
// The values come in one uniform block that the HD program fills each frame of a planet and
// clears after it. A uniform block that names no binding reads binding point 0, which nothing
// else of the game uses, so no program needs a uniform set on it. `hdSeed.z` is 0 when nothing is
// to change (another view, the weather off): the program then draws exactly what it drew.
//
// The values are read through an index the compiler cannot know (`hdSeed.w`, always 0), so the
// graphics card loads them only where the weather runs instead of keeping them in registers
// through the whole program: on small cards the busiest programs ran at half width otherwise.
//
// Needs the game's lighting block (`toSun`, `planet`, `daylight`, `terrainLight`).
//
// HD-3b: with `HD_CLOUD_MAP` defined (and `clouds.glsl` before this text), the clouds' shadows,
// and the mist's banks, come from the planet's weather map (`hdCloudMap`, bound through the
// game's `samplers` hook) instead of the noise; snow lies by the season and the latitude of each
// pixel (`hdSnowLying`), the same at every zoom.
layout(std140) uniform HdWeather {
    vec4 hdData[13];  // the values named below, in order
    uvec4 hdSeed;     // x: seed of the cloud noise; y: octaves of the clouds;
                      // z: 1 to apply the weather, + 2 for the fine detail (puddles, rings,
                      // patches of snow); w: 0, the base of the index
};
vec4 hdValue(uint i) {
    return hdData[hdSeed.w + i];
}
// rgb: colour of the fog
#define hdFog hdValue(0u)
// x: fog density per tile; y: mist density over the view's distance; z: the mist's height
// falloff, tiles; w: the planet's radius, tiles
#define hdFogShape hdValue(1u)
// xyz: the eye; w: distance from the eye to the point looked at
#define hdEye hdValue(2u)
// x: most fog at playing distance; y: most fog far off; z: share of that on units and
// buildings; w: light scattered sunward
#define hdCaps hdValue(3u)
// rgb: colour of the haze toward the sun
#define hdSunGlow hdValue(4u)
// x: wet ground; y: 0 (snow lying is `hdSeason`'s, HD-3b); z: rain falling (rings); w: seconds
#define hdGround hdValue(5u)
// x: cover; y: shadow strength; z: noise scale per tile; w: cloud height
#define hdCloud hdValue(6u)
// xyz: how far the clouds have drifted (noise units); w: clouds seen from above
#define hdDrift hdValue(7u)
// rgb: lightning's colour; a: its strength
#define hdFlash hdValue(8u)
// x: saturation; y: brightness; z: warmth (sand); w: top of the lowland
#define hdGrade hdValue(9u)
// x: how deep in winter the north (+y) is, 0 to 1; y: the south; z: 1 to lay snow; w: 0
#define hdSeason hdValue(10u)
// xy: the cloud layer's turn (cosine, sine); z: how far its map has faded in; w: 1 to read the
// map (`hdCloudMap`)
#define hdLayer hdValue(11u)
// xyz: up at the point looked at; w: the map's threshold moved there (shown weather only)
#define hdLayerAt hdValue(12u)

#ifdef HD_CLOUD_MAP
uniform sampler2D hdCloudMap;
#endif

// Integer mixing for the rings' cells.
uint hdMix(uint h) {
    h ^= h >> 16;
    h *= 0x7FEB352Du;
    h ^= h >> 15;
    h *= 0x846CA68Bu;
    return h ^ (h >> 16);
}

// A number in [0, 1) for a lattice corner, in float arithmetic only (cheaper than integer
// mixing on small cards); the same function as `weather::corner`.
float hdCorner(vec3 c) {
    vec3 p = fract(c * 0.1031);
    p += dot(p, p.zyx + 31.32);
    return fract((p.x + p.y) * p.z);
}

// The same function as `weather::pixel_noise`: value noise in [0, 1], the lattice shifted by the
// seed.
float hdNoise(vec3 p) {
    vec3 i = floor(p);
    vec3 f = p - i;
    vec3 u = f * f * (3.0 - 2.0 * f);
    i += vec3(float(hdSeed.x & 1023u), float((hdSeed.x >> 10) & 1023u), 0.0);
    float x00 = mix(hdCorner(i), hdCorner(i + vec3(1.0, 0.0, 0.0)), u.x);
    float x10 = mix(hdCorner(i + vec3(0.0, 1.0, 0.0)), hdCorner(i + vec3(1.0, 1.0, 0.0)), u.x);
    float x01 = mix(hdCorner(i + vec3(0.0, 0.0, 1.0)), hdCorner(i + vec3(1.0, 0.0, 1.0)), u.x);
    float x11 = mix(hdCorner(i + vec3(0.0, 1.0, 1.0)), hdCorner(i + vec3(1.0, 1.0, 1.0)), u.x);
    return mix(mix(x00, x10, u.y), mix(x01, x11, u.y), u.z);
}

// The same function as `weather::cloud_density`: cloud at a point `q` of the cloud layer.
// `field` is the noise before the cover's threshold, which the mist's banks follow too. The
// octaves run in a loop whose count comes from the block (`hdSeed.y`), so the compiler keeps one
// copy of the noise instead of unrolling three: a short program stays fast on small GPUs.
float hdClouds(vec3 q, int octaves, out float field) {
    vec3 p = q * hdCloud.z + hdDrift.xyz;
    float n = 0.0;
    float amp = 0.55;
    for (int o = 0; o < octaves; ++o) {
        n += amp * hdNoise(p);
        amp *= 0.5;
        p = p * 2.13 + vec3(17.0, 5.0, 11.0);
    }
    field = n * (1.0 / 0.9625);
    float start = 0.74 - 0.5 * clamp(hdCloud.x, 0.0, 1.0);
    return hdCloud.x > 0.0 ? smoothstep(start, start + 0.16, field) : 0.0;
}

// Rings where drops strike water and puddles: one per cell of half a tile, growing and fading.
// One hash gives the ring's centre and its phase.
float hdRings(vec3 w, float t) {
    vec3 p = w * 2.0;
    vec3 i = floor(p);
    uvec3 h3 = uvec3(ivec3(i)) * uvec3(0x8DA6B343u, 0xD8163841u, 0xCB1AB31Fu);
    uint h = hdMix(h3.x ^ h3.y ^ h3.z ^ hdSeed.x);
    vec3 centre = i + vec3(uvec3(h, h >> 8, h >> 16) & 255u) * (1.0 / 256.0);
    float phase = fract(t * 1.4 + float(h >> 24) * (1.0 / 256.0));
    float r = phase * 0.45;
    float ring = 1.0 - smoothstep(0.0, 0.06, abs(distance(p, centre) - r));
    return ring * (1.0 - phase);
}

// How much snow lies at `w` (up `up`) by the season: past the season's snow line (the same line
// as `weather::snow_line`), its edge broken by noise, and on high ground.
float hdSnowLying(vec3 w, vec3 up) {
    if (hdSeason.z <= 0.0) return 0.0;
    float lat = degrees(asin(min(abs(up.y), 1.0)));
    float line = HD_SNOW_SUMMER - HD_SNOW_SWING * (up.y >= 0.0 ? hdSeason.x : hdSeason.y);
    float high = length(w) - hdFogShape.w;
    if (lat < line - 12.0 && high < 2.4) return 0.0;
    float n = 0.65 * hdNoise(w * 0.035) + 0.35 * hdNoise(w * 0.13 + vec3(13.0, 7.0, 3.0));
    float byLat = smoothstep(-3.0, 3.0, lat - line + (n - 0.5) * 18.0);
    float byHeight = smoothstep(3.0, 4.5, high + (n - 0.5) * 1.2);
    return max(byLat, byHeight) * hdSeason.z;
}

bool hdOn() {
    return (hdSeed.z & 1u) != 0u && planet == 1;
}

// `colour` of a fragment at `w` with normal `n`, through the weather. `kind`: 0 land, 1 sea,
// 2 terrain features (trees, rocks), 3 buildings and units, 4 grass, 5 stains.
vec3 hdWeather(vec3 colour, vec3 w, vec3 n, int kind) {
    vec3 up = normalize(w);
    n = normalize(n);
    float day = daylight(w);
    float level = max(dot(n, up), 0.0);
    float d = distance(w, hdEye.xyz);
    vec3 toEye = (hdEye.xyz - w) / max(d, 1e-3);

    // One sample of the cloud layer: where the sun's ray from `w` crosses it (the clouds'
    // shadows, drifting over everything), or, when the eye looks down from above the layer, where
    // its ray meets the layer (the clouds seen from above, which hide their own shadows).
    float height = length(w) - hdFogShape.w;
    vec3 q = w + toSun * (hdCloud.w - height) / max(dot(up, toSun), 0.2);
    float seen = 0.0;
    if (hdDrift.w > 0.0) {
        float rc = hdFogShape.w + hdCloud.w;
        vec3 ray = -toEye;
        float b = dot(hdEye.xyz, ray);
        float c = dot(hdEye.xyz, hdEye.xyz) - rc * rc;
        float disc = b * b - c;
        if (c > 0.0 && disc > 0.0) {
            float t = -b - sqrt(disc);
            if (t > 0.0 && t < d) {
                q = hdEye.xyz + ray * t;
                seen = hdDrift.w;
            }
        }
    }
    float field;
    float cloud;
    bool banded;
#ifdef HD_CLOUD_MAP
    if (hdLayer.w > 0.0) {
        vec3 dq = normalize(q);
        field = textureLod(hdCloudMap, hdCloudUv(dq, hdLayer.xy), 0.0).r;
        float nearby = 1.0 - smoothstep(50.0, 140.0, distance(dq, hdLayerAt.xyz) * hdFogShape.w);
        cloud = hdCloudDensity(field, hdLayerAt.w * nearby) * hdLayer.z;
        banded = true;
    } else
#endif
    {
        // No noise at all under a clear sky without mist banks.
        int octaves = (hdCloud.x > 0.0 || hdFogShape.y > 0.1) ? int(hdSeed.y) : 0;
        cloud = hdClouds(q, octaves, field);
        banded = octaves > 0;
    }
    float shade = 1.0 - hdCloud.y * cloud * day * (1.0 - seen);
    colour *= shade;

    // One noise for the puddles and the snow's patches (with the fine detail only).
    float wet = hdGround.x;
    float snow = hdSnowLying(w, up);
    bool detail = (hdSeed.z & 2u) != 0u;
    float spot = detail && (wet > 0.0 || snow > 0.0) && kind != 1 ? hdNoise(w * 1.1 + vec3(31.0)) : 0.5;

    // Wet ground: darker, with a sheen and puddles that mirror the sky.
    if (wet > 0.0 && kind != 1) {
        float dark = (kind == 0 || kind == 4) ? 0.36 : (kind == 5 ? 0.15 : 0.22);
        colour *= 1.0 - dark * wet;
        vec3 r = reflect(-toEye, n);
        float glint = pow(max(dot(r, toSun), 0.0), 40.0) * day;
        colour += vec3(0.5) * glint * wet * level * (kind == 0 ? 1.0 : 0.5);
        if (kind == 0) {
            float puddle = smoothstep(0.7, 0.76, spot) * smoothstep(0.95, 0.99, level) * wet;
            float grazing = pow(1.0 - max(dot(toEye, up), 0.0), 2.0);
            vec3 sky = hdFog.rgb * (0.3 + 0.25 * day);
            colour = mix(colour, sky, puddle * (0.3 + 0.4 * grazing));
            colour += vec3(0.9) * pow(max(dot(reflect(-toEye, up), toSun), 0.0), 120.0) * day * puddle;
            if (detail && hdGround.z > 0.0 && d < 2.0 * hdEye.w) {
                colour += vec3(0.35) * hdRings(w, hdGround.w) * puddle * hdGround.z * (0.4 + 0.6 * day);
            }
        }
    }
    if (detail && kind == 1 && hdGround.z > 0.0 && d < 2.0 * hdEye.w) {
        colour += vec3(0.22) * hdRings(w, hdGround.w) * hdGround.z * (0.4 + 0.6 * day);
    }

    // Snow lying on what faces up: patches first, then a cover.
    if (snow > 0.0 && kind != 1 && kind != 5) {
        float lies = smoothstep(0.3, 0.85, level) * 0.55 + (1.0 - spot) * 0.45;
        float cover = smoothstep(1.0 - snow, 1.0 - snow + 0.25, lies) * (kind == 3 ? 0.8 : 0.92)
                    * smoothstep(0.02, 0.2, length(w) - hdFogShape.w);  // none under the sea
        if (cover > 0.0) {
            vec3 white = vec3(0.80, 0.83, 0.88) * min(terrainLight(w, n), vec3(1.0)) * shade;
            colour = mix(colour, white, cover);
        }
    }

    // Lightning lights everything from above.
    colour += hdFlash.rgb * hdFlash.a * (0.3 + 0.7 * level);

    // Fog over the distance, and mist lying in banks on the low ground, drifting slowly with the
    // clouds; the mist is measured against the view's own distance, so it looks the same at
    // every zoom, and thins away above the lowland (`hdGrade.w` tiles above the sea).
    float layer = exp(-max(height - hdGrade.w, 0.0) / hdFogShape.z);
    float banks = banded ? 0.3 + 1.2 * field : 0.9;
    float tau = hdFogShape.x * d + hdFogShape.y * banks * layer * d / max(hdEye.w, 1.0);
    float amount = 1.0 - exp(-tau);
    float cap = mix(hdCaps.x, hdCaps.y, smoothstep(1.2 * hdEye.w, 2.8 * hdEye.w, d));
    if (kind == 3) cap *= hdCaps.z;
    amount = min(amount, cap);
    float sunward = pow(max(dot(-toEye, toSun), 0.0), 6.0) * hdCaps.w;
    colour = mix(colour, hdFog.rgb + hdSunGlow.rgb * sunward, amount);

    // The clouds seen from above.
    if (seen > 0.0) {
        vec3 white = vec3(0.95, 0.96, 0.98) * (0.2 + 0.8 * daylight(q)) * (0.82 + 0.18 * cloud);
        colour = mix(colour, white, cloud * seen);
    }

    // The weather's light: greyer under cloud, warmer in sand.
    float grey = dot(colour, vec3(0.299, 0.587, 0.114));
    colour = mix(vec3(grey), colour, hdGrade.x) * hdGrade.y;
    colour *= vec3(1.0 + 0.10 * hdGrade.z, 1.0, 1.0 - 0.12 * hdGrade.z);
    return colour;
}
