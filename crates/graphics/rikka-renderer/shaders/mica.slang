import canvas.color;
import canvas.fx;

static const float3 LUMA = float3(0.3, 0.59, 0.11);

static const float GAMMA22 = 2.2;

static const float3x3 BT2020_TO_BT709 = float3x3(
    1.6604910, -0.5876411, -0.0728499,
    -0.1245505, 1.1328999, -0.0083494,
    -0.0181508, -0.1005789, 1.1187297);

static const float3x3 BT709_TO_BT2020 = float3x3(
    0.6274039, 0.3292830, 0.0433131,
    0.0690973, 0.9195404, 0.0113623,
    0.0163914, 0.0880133, 0.8955953);

static const float EPSILON = 1.0e-6;

float lum(float3 color) {
    return dot(color, LUMA);
}

float3 clip_color(float3 color) {
    float l = lum(color);
    float low = min(color.r, min(color.g, color.b));
    float high = max(color.r, max(color.g, color.b));
    if (low < 0.0) {
        color = l + (color - l) * l / max(l - low, EPSILON);
    }
    if (high > 1.0) {
        color = l + (color - l) * (1.0 - l) / max(high - l, EPSILON);
    }
    return color;
}

float3 set_lum(float3 color, float l) {
    return clip_color(color + (l - lum(color)));
}

float3 mica(float3 backdrop, float3 tint, float tint_opacity, float luminosity_opacity) {
    float3 luminous = lerp(backdrop, set_lum(backdrop, lum(tint)), luminosity_opacity);
    return lerp(luminous, set_lum(tint, lum(luminous)), tint_opacity);
}

float3 encoded(float3 color, bool linear) {
    if (!linear) {
        return color;
    }
    float3 sdr = clamp(mul(BT2020_TO_BT709, color), float3(0.0), float3(1.0));
    return pow(sdr, float3(GAMMA22_INVERSE));
}

float3 decoded(float3 color, bool linear) {
    if (!linear) {
        return color;
    }
    return mul(BT709_TO_BT2020, pow(color, float3(GAMMA22)));
}

float noise(float2 position) {
    return frac(52.9829189 * frac(dot(position, float2(0.06711056, 0.00583715))));
}

[shader("fragment")]
float4 fragment([[vk::location(0)]] float2 v_uv : TEXCOORD0, float4 position : SV_Position)
    : SV_Target {
    float4 bounds = fx_clamp_bounds();
    float4 sampled = fx_sample_level(clamp(fx_src_uv(v_uv), bounds.xy, bounds.zw), 0.0);
    if (sampled.a <= 0.0) {
        return float4(0.0);
    }
    bool linear = fx.params[2][1] > 0.5;
    float3 backdrop = encoded(sampled.rgb / sampled.a, linear);
    float3 material = mica(backdrop, fx.params[0].rgb, fx.params[0][3], fx.params[2][0]);
    if (!linear) {
        float2 shifted = position.xy + float2(5.588238, 5.588238);
        material += (noise(position.xy) - noise(shifted)) * (1.0 / 255.0);
    }
    return float4(decoded(clamp(material, float3(0.0), float3(1.0)), linear) * sampled.a,
                  sampled.a);
}
