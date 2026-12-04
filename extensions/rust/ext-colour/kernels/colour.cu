// ext-colour's kernels (P3.01): the same maths as `src/maths.rs`, in `float`. One thread a
// pixel. Each picture's rows are their pitch apart, in bytes; a pixel's channels are together.

// IEC 61966-2-1's matrix from linear sRGB to CIE XYZ, and its rows' sums, sRGB's white.
__constant__ float SRGB_TO_XYZ[3][3] = {
    {0.4124f, 0.3576f, 0.1805f},
    {0.2126f, 0.7152f, 0.0722f},
    {0.0193f, 0.1192f, 0.9505f},
};

__device__ float decode(float v) {
    return v <= 0.04045f ? v / 12.92f : powf((v + 0.055f) / 1.055f, 2.4f);
}

__device__ float lab_f(float t) {
    const float d = 6.0f / 29.0f;
    return t > d * d * d ? cbrtf(t) : t / (3.0f * d * d) + 4.0f / 29.0f;
}

// Linear sRGB `rgb` to CIELAB, into `lab`.
__device__ void to_lab(const float rgb[3], float lab[3]) {
    float f[3];
    for (int i = 0; i < 3; i++) {
        const float* row = SRGB_TO_XYZ[i];
        float xyz = row[0] * rgb[0] + row[1] * rgb[1] + row[2] * rgb[2];
        float white = row[0] + row[1] + row[2];
        f[i] = lab_f(xyz / white);
    }
    lab[0] = 116.0f * f[1] - 16.0f;
    lab[1] = 500.0f * (f[0] - f[1]);
    lab[2] = 200.0f * (f[1] - f[2]);
}

// Each pixel of an RGB picture of `T`s, scaled by `scale` to white at 1 and decoded from
// sRGB if `encoded`, to CIELAB in three floats.
template <typename T>
__device__ void lab(const char* in, unsigned long long in_pitch, char* out,
                    unsigned long long out_pitch, unsigned int width, unsigned int height,
                    unsigned int encoded, float scale) {
    unsigned int x = blockIdx.x * blockDim.x + threadIdx.x;
    unsigned int y = blockIdx.y * blockDim.y + threadIdx.y;
    if (x >= width || y >= height) {
        return;
    }
    const T* from = (const T*)(in + y * in_pitch) + 3 * x;
    float* to = (float*)(out + y * out_pitch) + 3 * x;
    float rgb[3];
    for (int k = 0; k < 3; k++) {
        float v = (float)from[k] * scale;
        rgb[k] = encoded ? decode(v) : v;
    }
    to_lab(rgb, to);
}

extern "C" __global__ void lab_u8(const char* in, unsigned long long in_pitch, char* out,
                                  unsigned long long out_pitch, unsigned int width,
                                  unsigned int height, unsigned int encoded, float scale) {
    lab<unsigned char>(in, in_pitch, out, out_pitch, width, height, encoded, scale);
}

extern "C" __global__ void lab_u16(const char* in, unsigned long long in_pitch, char* out,
                                   unsigned long long out_pitch, unsigned int width,
                                   unsigned int height, unsigned int encoded, float scale) {
    lab<unsigned short>(in, in_pitch, out, out_pitch, width, height, encoded, scale);
}

extern "C" __global__ void lab_f32(const char* in, unsigned long long in_pitch, char* out,
                                   unsigned long long out_pitch, unsigned int width,
                                   unsigned int height, unsigned int encoded, float scale) {
    lab<float>(in, in_pitch, out, out_pitch, width, height, encoded, scale);
}

__device__ float delta_e76(const float* p, const float* q) {
    float dl = q[0] - p[0], da = q[1] - p[1], db = q[2] - p[2];
    return sqrtf(dl * dl + da * da + db * db);
}

// `c`⁷ over `c`⁷ + 25⁷.
__device__ float vivid(float c) {
    float c7 = powf(c, 7.0f);
    return c7 / (c7 + 6103515625.0f);
}

__device__ float hue(float a, float b) {
    if (a == 0.0f && b == 0.0f) {
        return 0.0f;
    }
    float h = atan2f(b, a) * 57.29577951308232f;
    return h < 0.0f ? h + 360.0f : h;
}

__device__ float cos_deg(float degrees) {
    return cosf(degrees * 0.017453292519943295f);
}

// CIEDE2000, by Sharma, Wu and Dalal's steps, as `delta_e00` in `src/maths.rs`.
__device__ float delta_e00(const float* p, const float* q) {
    float l1 = p[0], a1 = p[1], b1 = p[2];
    float l2 = q[0], a2 = q[1], b2 = q[2];
    float mean_chroma = (hypotf(a1, b1) + hypotf(a2, b2)) / 2.0f;
    float g = 0.5f * (1.0f - sqrtf(vivid(mean_chroma)));
    a1 *= 1.0f + g;
    a2 *= 1.0f + g;
    float c1 = hypotf(a1, b1), c2 = hypotf(a2, b2);
    float h1 = hue(a1, b1), h2 = hue(a2, b2);
    float dl = l2 - l1, dc = c2 - c1;
    bool both = c1 * c2 != 0.0f;
    float dh;
    if (!both) {
        dh = 0.0f;
    } else if (fabsf(h2 - h1) <= 180.0f) {
        dh = h2 - h1;
    } else if (h2 - h1 > 180.0f) {
        dh = h2 - h1 - 360.0f;
    } else {
        dh = h2 - h1 + 360.0f;
    }
    float dh_big = 2.0f * sqrtf(c1 * c2) * sinf(dh * 0.5f * 0.017453292519943295f);
    float l = (l1 + l2) / 2.0f, c = (c1 + c2) / 2.0f;
    float h;
    if (!both) {
        h = h1 + h2;
    } else if (fabsf(h1 - h2) <= 180.0f) {
        h = (h1 + h2) / 2.0f;
    } else if (h1 + h2 < 360.0f) {
        h = (h1 + h2 + 360.0f) / 2.0f;
    } else {
        h = (h1 + h2 - 360.0f) / 2.0f;
    }
    float t = 1.0f - 0.17f * cos_deg(h - 30.0f) + 0.24f * cos_deg(2.0f * h) +
              0.32f * cos_deg(3.0f * h + 6.0f) - 0.20f * cos_deg(4.0f * h - 63.0f);
    float rotation = 30.0f * expf(-powf((h - 275.0f) / 25.0f, 2.0f));
    float rc = 2.0f * sqrtf(vivid(c));
    float l50 = (l - 50.0f) * (l - 50.0f);
    float sl = 1.0f + 0.015f * l50 / sqrtf(20.0f + l50);
    float sc = 1.0f + 0.045f * c;
    float sh = 1.0f + 0.015f * c * t;
    float rt = -sinf(2.0f * rotation * 0.017453292519943295f) * rc;
    dl /= sl;
    dc /= sc;
    dh_big /= sh;
    return sqrtf(dl * dl + dc * dc + dh_big * dh_big + rt * dc * dh_big);
}

// Each pixel's difference from CIELAB picture `a` to `b`, or, `b` null, to the colour
// (`l`, `a_`, `b_`): by CIEDE2000 if `formula` is 1, else ΔE*ab. One float a pixel.
extern "C" __global__ void delta_e(const char* a, unsigned long long a_pitch, const char* b,
                                   unsigned long long b_pitch, char* out,
                                   unsigned long long out_pitch, unsigned int width,
                                   unsigned int height, unsigned int formula, float l, float a_,
                                   float b_) {
    unsigned int x = blockIdx.x * blockDim.x + threadIdx.x;
    unsigned int y = blockIdx.y * blockDim.y + threadIdx.y;
    if (x >= width || y >= height) {
        return;
    }
    const float* p = (const float*)(a + y * a_pitch) + 3 * x;
    float reference[3] = {l, a_, b_};
    const float* q = b ? (const float*)(b + y * b_pitch) + 3 * x : reference;
    float* to = (float*)(out + y * out_pitch) + x;
    *to = formula == 1 ? delta_e00(p, q) : delta_e76(p, q);
}
