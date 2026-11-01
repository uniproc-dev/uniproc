StructuredBuffer<uint4> points : register(t0);
RWStructuredBuffer<float2> output_points : register(u0);
cbuffer View : register(b0) {
    uint count;
    uint2 begin;
    float inverse_span;
    float width;
    float height;
    float log_minimum;
    float inverse_log_span;
};
[numthreads(256, 1, 1)]
void main(uint3 id : SV_DispatchThreadID) {
    if (id.x >= count) return;
    uint4 sample = points[id.x];
    uint low = sample.x - begin.x;
    uint high = sample.y - begin.y - (sample.x < begin.x ? 1 : 0);
    float at = (float)high * 4294967296.0 + (float)low;
    float duration = ((float)sample.w * 4294967296.0 + (float)sample.z) * 1e-7;
    output_points[id.x] = float2(at * inverse_span * width,
        height * (1.0 - (log2(max(duration, 0.1)) - log_minimum) * inverse_log_span));
}
