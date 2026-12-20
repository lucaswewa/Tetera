// Calibration targets on the GPU (P1.18a, ADR-0023): the twin of tetera-sim's `targets`. Each
// thread lights one sensor pixel of a flat target: where the pixel looks on the slide, the
// target's transmittance there, blurred by a Gaussian, and the light's intensity, unevenness,
// vignetting and colour, into the field's red, green and blue.

#define MICROMETER_PITCH 10.0f
#define MICROMETER_LINE 1.0f
#define MICROMETER_LINE_T 0.05f
#define MICROMETER_HALF 1000.0f
#define CHART_COLUMNS 6
#define CHART_ROWS 4
#define PATCH 150.0f
#define PATCH_PITCH 180.0f
#define CHECKERBOARD_SIDE 10.0f
#define CHECKERBOARD_DARK 0.05f
#define CHECKERBOARD_HALF 3000.0f
#define CHECKERBOARD_REACH 32

// The error function, by Abramowitz and Stegun's 7.1.26, as tetera-sim's `erf`.
__device__ float erf_as(float x)
{
    float a = fabsf(x);
    float t = 1.0f / (1.0f + 0.3275911f * a);
    float poly = ((((1.0614054f * t - 1.453152f) * t + 1.4214138f) * t - 0.28449674f) * t
        + 0.2548296f) * t;
    float y = 1.0f - poly * expf(-a * a);
    return x < 0.0f ? -y : y;
}

__device__ float phi(float z)
{
    return 0.5f * (1.0f + erf_as(z * 0.70710678f));
}

__device__ float band(float d, float half, float sigma)
{
    return phi((d + half) / sigma) - phi((d - half) / sigma);
}

// A checkerboard's square wave along one axis at `r` from its centre, blurred by `sigma`, as
// tetera-sim's `checker_wave`: the value from -1 to 1, summed over each square within 3 sigma
// (at least its two neighbours, at most CHECKERBOARD_REACH either side), and the square's
// index in `index`.
__device__ float checker_wave(float r, float sigma, float* index)
{
    float i = floorf(r / CHECKERBOARD_SIDE);
    float middle = (i + 0.5f) * CHECKERBOARD_SIDE;
    int reach = (int)ceilf(3.0f * sigma / CHECKERBOARD_SIDE);
    reach = min(max(reach, 1), CHECKERBOARD_REACH);
    float wave = 0.0f;
    for (int k = -reach; k <= reach; k++) {
        float sign = (k % 2 == 0) ? 1.0f : -1.0f;
        float d = r - middle - (float)k * CHECKERBOARD_SIDE;
        wave += sign * band(d, CHECKERBOARD_SIDE / 2.0f, sigma);
    }
    *index = i;
    return wave;
}

// `rgb`, three to a pixel, lit through the target at (tx, ty) on the slide: `kind` 0 the
// micrometer, 1 the chart, whose patches' values `chart` holds, 24 × 3, 2 the checkerboard. The sensor's middle
// looks at (cx, cy), its pixels `pixel` µm at the sample, its rows at the angle whose cosine
// and sine are `cosa` and `sina`.
extern "C" __global__ void target_light(
    float* rgb, int width, int height, double cx, double cy, double pixel, double cosa,
    double sina, int kind, double tx, double ty, float sigma, const float* chart,
    float intensity, float unevenness, float vignetting, float wr, float wg, float wb)
{
    int col = blockIdx.x * blockDim.x + threadIdx.x;
    int row = blockIdx.y * blockDim.y + threadIdx.y;
    if (col >= width || row >= height) {
        return;
    }
    double uu = ((double)col + 0.5 - (double)width / 2.0) * pixel;
    double vv = ((double)row + 0.5 - (double)height / 2.0) * pixel;
    double x = cx + uu * cosa - vv * sina;
    double y = cy + uu * sina + vv * cosa;
    float rx = (float)(x - tx);
    float ry = (float)(y - ty);
    float t[3] = {1.0f, 1.0f, 1.0f};
    if (kind == 2) {
        if (fabsf(rx) <= CHECKERBOARD_HALF && fabsf(ry) <= CHECKERBOARD_HALF) {
            float ix;
            float iy;
            float bx = checker_wave(rx, sigma, &ix);
            float by = checker_wave(ry, sigma, &iy);
            float parity = fmodf(ix + iy, 2.0f);
            float sign = (parity == 0.0f) ? 1.0f : -1.0f;
            float clear = (1.0f + CHECKERBOARD_DARK) / 2.0f;
            float swing = (1.0f - CHECKERBOARD_DARK) / 2.0f;
            t[0] = t[1] = t[2] = clear + swing * sign * bx * by;
        }
    } else if (kind == 0) {
        float reach = MICROMETER_HALF + 0.5f;
        if (fabsf(rx) <= reach && fabsf(ry) <= reach) {
            float dx = rx - MICROMETER_PITCH * roundf(rx / MICROMETER_PITCH);
            float dy = ry - MICROMETER_PITCH * roundf(ry / MICROMETER_PITCH);
            float half = MICROMETER_LINE / 2.0f;
            float lx = 1.0f - (1.0f - MICROMETER_LINE_T) * band(dx, half, sigma);
            float ly = 1.0f - (1.0f - MICROMETER_LINE_T) * band(dy, half, sigma);
            t[0] = t[1] = t[2] = lx * ly;
        }
    } else {
        float i = fminf(fmaxf(roundf(rx / PATCH_PITCH + 2.5f), 0.0f), (float)(CHART_COLUMNS - 1));
        float j = fminf(fmaxf(roundf(ry / PATCH_PITCH + 1.5f), 0.0f), (float)(CHART_ROWS - 1));
        float dx = rx - (i - 2.5f) * PATCH_PITCH;
        float dy = ry - (j - 1.5f) * PATCH_PITCH;
        float b = band(dx, PATCH / 2.0f, sigma) * band(dy, PATCH / 2.0f, sigma);
        int p = (int)j * CHART_COLUMNS + (int)i;
        for (int c = 0; c < 3; c++) {
            t[c] = 1.0f + (chart[3 * p + c] - 1.0f) * b;
        }
    }
    float u = ((float)col + 0.5f) / (float)width * 2.0f - 1.0f;
    float v = ((float)row + 0.5f) / (float)height * 2.0f - 1.0f;
    float uneven = 1.0f + unevenness * (0.6f * u - 0.3f * v + 0.1f * u * v);
    float vignette = 1.0f - vignetting * (u * u + v * v) / 2.0f;
    float k = intensity * uneven * vignette;
    float warmth[3] = {wr, wg, wb};
    for (int c = 0; c < 3; c++) {
        rgb[3 * (row * width + col) + c] = k * warmth[c] * t[c];
    }
}
