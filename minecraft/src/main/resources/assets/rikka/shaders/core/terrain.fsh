#version 330
#extension GL_ARB_separate_shader_objects : require

#include <minecraft:fog.glsl>
#include <minecraft:globals.glsl>
#include <minecraft:texture_sampling.glsl>
#include <minecraft:oit.glsl>
#include <minecraft:terrainglobals.glsl>
#ifndef MULTIDRAW_TERRAIN
    #include <minecraft:chunksection.glsl>
#endif

uniform sampler2D Sampler0;
#ifdef IMPROVED_FOG
uniform sampler2D SkySampler;
#ifdef CLOUDS_IN_FOG
uniform sampler2D CloudsSampler;
uniform sampler2D CloudsDepthSampler;
#endif
#endif

#ifdef CHECK_WATER_MASK
uniform sampler2D WaterMaskSampler;
#endif

layout(location = 0) in float sphericalVertexDistance;
layout(location = 1) in float cylindricalVertexDistance;
layout(location = 2) in vec4 vertexColor;
layout(location = 3) in vec2 texCoord0;
layout(location = 4) in float chunkVisibility;

#ifndef OIT_ALPHA_ONLY
layout(location = 0) out vec4 fragColor;
#endif

const float ENVIRONMENTAL_BACKGROUND_BLEND_START = 0.9;

vec4 sampleMinified(sampler2D source, vec2 uv, vec2 pixelSize) {
    vec2 du = dFdx(uv);
    vec2 dv = dFdy(uv);
    vec2 texelScreenSize = sqrt(du * du + dv * dv);
    float minPixelSize = min(pixelSize.x, pixelSize.y);
    float blendFactor = smoothstep(minPixelSize, minPixelSize * 2.0, max(texelScreenSize.x, texelScreenSize.y));
    vec4 nearestColor = vec4(0.0);
    if (blendFactor < 1.0) {
        nearestColor = sampleNearest(source, uv, pixelSize, du, dv, texelScreenSize);
    }
    vec4 filteredColor = vec4(0.0);
    if (blendFactor > 0.0) {
        float mipLevel = max(0.0, log2(sqrt(length(du) * length(dv)) / minPixelSize));
        filteredColor = textureLod(source, uv, mipLevel);
    }
    return mix(nearestColor, filteredColor, blendFactor);
}

#ifdef IMPROVED_FOG
vec3 sampleBackgroundColor(ivec2 pixelCoords) {
    vec3 skyColor = texelFetch(SkySampler, pixelCoords, 0).rgb;
    #ifdef CLOUDS_IN_FOG
    vec4 cloudColor = texelFetch(CloudsSampler, pixelCoords, 0);
    float cloudDepth = texelFetch(CloudsDepthSampler, pixelCoords, 0).r;
    float cloudsBehind = step(cloudDepth, gl_FragCoord.z);
    return mix(skyColor, cloudColor.rgb / (cloudColor.a > 0.0 ? cloudColor.a : 1.0), cloudColor.a * cloudsBehind);
    #else
    return skyColor;
    #endif
}
#endif

#ifndef OIT_ALPHA_ONLY
vec4 calculateFinalColor(vec4 color) {
    float environmentalValue = linear_fog_value(sphericalVertexDistance, FogEnvironmentalStart, FogEnvironmentalEnd);
    float renderDistanceValue = linear_fog_value(cylindricalVertexDistance, FogRenderDistanceStart, FogRenderDistanceEnd);
    float environmentalBackgroundValue = smoothstep(ENVIRONMENTAL_BACKGROUND_BLEND_START, 1.0, environmentalValue);
    float fogValue = max(environmentalValue, renderDistanceValue);
    float backgroundFogValue = max(environmentalBackgroundValue, renderDistanceValue);

    if (backgroundFogValue > 0.0 || chunkVisibility < 1.0) {
        #ifdef IMPROVED_FOG
        vec3 backgroundColor = sampleBackgroundColor(ivec2(gl_FragCoord.xy));
        vec3 targetColor = mix(FogColor.rgb, backgroundColor, backgroundFogValue);
        #else
        vec3 backgroundColor = FogColor.rgb;
        vec3 targetColor = backgroundColor;
        #endif
        vec3 foggedColor = mix(color.rgb, targetColor, fogValue);
        vec3 foggedFadedColor = mix(backgroundColor, foggedColor, chunkVisibility);
        color = vec4(foggedFadedColor, color.a);
    } else {
        color.rgb = mix(color.rgb, FogColor.rgb, fogValue);
    }
    #ifdef OIT_ACCUMULATE
    color = sampleColorForAccumulation(color);
    #endif

    return color;
}
#endif

void main() {
    vec2 pixelSize = 1.0f / TextureSize;
    vec4 color = (UseRgss == 1 ? sampleMinified(Sampler0, texCoord0, pixelSize) : sampleNearest(Sampler0, texCoord0, pixelSize)) * vertexColor;
    #ifdef ALPHA_CUTOUT
    if (color.a < ALPHA_CUTOUT) {
        discard;
    }
    #endif

    #ifdef CHECK_WATER_MASK
    float waterMaskDepth = texelFetch(WaterMaskSampler, ivec2(gl_FragCoord.xy), 0).r;
    if (gl_FragCoord.z <= waterMaskDepth) {
        discard;
    }
    #endif

    #ifdef OIT_ALPHA_ONLY
    executeAlphaOnlyPhase(gl_FragCoord.z, color.a);
    #else
    fragColor = calculateFinalColor(color);
    #endif
}
