StructuredBuffer<uint4> points : register(t0);
cbuffer View : register(b0) {
    uint count;
    uint2 begin;
    float inverse_span;
    float width;
    float height;
    float log_minimum;
    float inverse_log_span;
};
struct Pixel { float4 position : SV_Position; float2 local : TEXCOORD0; };
Pixel vs_main(uint vertex : SV_VertexID, uint instance : SV_InstanceID) {
    uint4 sample = points[instance];
    uint low = sample.x - begin.x;
    uint high = sample.y - begin.y - (sample.x < begin.x ? 1 : 0);
    float at = (float)high * 4294967296.0 + (float)low;
    float duration = ((float)sample.w * 4294967296.0 + (float)sample.z) * 1e-7;
    float2 center = float2(at * inverse_span * width,
        height * (1.0 - (log2(max(duration, 0.1)) - log_minimum) * inverse_log_span));
    const float2 corners[6] = { float2(-1,-1),float2(1,-1),float2(1,1),float2(-1,-1),float2(1,1),float2(-1,1) };
    Pixel output;
    output.local = corners[vertex];
    float2 pixel = center + output.local * 2.5;
    output.position = float4(pixel.x / width * 2.0 - 1.0, 1.0 - pixel.y / height * 2.0, 0.0, 1.0);
    return output;
}
float4 ps_main(Pixel input) : SV_Target {
    clip(1.0 - dot(input.local, input.local));
    return float4(0.2, 0.7, 1.0, 1.0);
}
