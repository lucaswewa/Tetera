// Depth from focus on the GPU (P3.06b): the twins of `src/focus.rs` and `src/depth.rs`, one
// thread a pixel, or a row. Each does the CPU's arithmetic in the CPU's order, and `build.rs`
// compiles them without fused multiply-adds, so that their floats are the CPU's: the measure,
// the peaks and the picture bit for bit, and the depths but for the last bit of a logarithm.
//
// Images are packed, a row's samples after the last's; colour is 8-bit RGB, interleaved.

#include <cfloat>

// Rec. 709's luma of the pixel at `i`, from 0 to 1: `focus::luma`.
__device__ float luma(const unsigned char* rgb, unsigned long long i) {
    float sum = 0.0f;
    sum = sum + (float)rgb[3 * i] * 0.2126f;
    sum = sum + (float)rgb[3 * i + 1] * 0.7152f;
    sum = sum + (float)rgb[3 * i + 2] * 0.0722f;
    return sum / 255.0f;
}

// The modified Laplacian of the colour picture `rgb`'s luma, its second differences
// `spacing` pixels apart, a neighbour past the edge the edge's pixel: `focus::modified_laplacian`.
extern "C" __global__ void modified_laplacian(const unsigned char* rgb, float* out,
                                              unsigned int width, unsigned int height,
                                              unsigned int spacing) {
    unsigned long long i = (unsigned long long)blockIdx.x * blockDim.x + threadIdx.x;
    unsigned long long n = (unsigned long long)width * height;
    if (i >= n) return;
    unsigned int x = (unsigned int)(i % width), y = (unsigned int)(i / width);
    unsigned int left = x >= spacing ? x - spacing : 0;
    unsigned int right = min(x + spacing, width - 1);
    unsigned int up = y >= spacing ? y - spacing : 0;
    unsigned int down = min(y + spacing, height - 1);
    unsigned long long row = (unsigned long long)y * width;
    float here = 2.0f * luma(rgb, i);
    float across = here - luma(rgb, row + left) - luma(rgb, row + right);
    float along = here - luma(rgb, (unsigned long long)up * width + x) -
                  luma(rgb, (unsigned long long)down * width + x);
    out[i] = fabsf(across) + fabsf(along);
}

// Along each row, the sum of `values` over `radius` pixels either side, cut to the row's ends:
// one thread a row, its running sum in doubles, as `focus::running`.
extern "C" __global__ void window_across(const float* values, float* out, unsigned int width,
                                         unsigned int height, unsigned int radius) {
    unsigned int y = blockIdx.x * blockDim.x + threadIdx.x;
    if (y >= height) return;
    const float* row = values + (unsigned long long)y * width;
    float* into = out + (unsigned long long)y * width;
    unsigned int first = min(radius, width - 1);
    double sum = 0.0;
    for (unsigned int x = 0; x <= first; ++x) sum += (double)row[x];
    for (unsigned int x = 0; x < width; ++x) {
        into[x] = (float)sum;
        if ((unsigned long long)x + radius + 1 < width) sum += (double)row[x + radius + 1];
        if (x >= radius) sum -= (double)row[x - radius];
    }
}

// Down each column, the sum of the rows' sums `across` over `radius` rows either side, cut to
// the frame, in doubles from the top: the window's sum, as `focus::window_sum`.
extern "C" __global__ void window_down(const float* across, float* out, unsigned int width,
                                       unsigned int height, unsigned int radius) {
    unsigned long long i = (unsigned long long)blockIdx.x * blockDim.x + threadIdx.x;
    unsigned long long n = (unsigned long long)width * height;
    if (i >= n) return;
    unsigned int x = (unsigned int)(i % width), y = (unsigned int)(i / width);
    unsigned int top = y >= radius ? y - radius : 0;
    unsigned int bottom = min(y + radius, height - 1);
    double sum = 0.0;
    for (unsigned int yy = top; yy <= bottom; ++yy) {
        sum += (double)across[(unsigned long long)yy * width + x];
    }
    out[i] = (float)sum;
}

// Plane `k`'s measures added to the peaks, given the plane before's, `before` (the measures
// themselves for the first): `depth::Peaks::add`.
extern "C" __global__ void add_plane(const float* measure, const float* before,
                                     unsigned short* best, float* top, float* below,
                                     float* above, float* floor_, unsigned int n,
                                     unsigned int k) {
    unsigned int i = blockIdx.x * blockDim.x + threadIdx.x;
    if (i >= n) return;
    float f = measure[i];
    floor_[i] = k == 0 ? f : fminf(floor_[i], f);
    if (k == 0) {
        top[i] = f;
    } else if (f > top[i]) {
        best[i] = (unsigned short)k;
        top[i] = f;
        below[i] = before[i];
    } else if (k == (unsigned int)best[i] + 1) {
        above[i] = f;
    }
}

// Where the Gaussian through three measures peaks, in planes from the middle: `depth::gaussian_peak`.
__device__ double gaussian_peak(float below, float peak, float above) {
    double l0 = log((double)fmaxf(below, FLT_MIN));
    double l1 = log((double)fmaxf(peak, FLT_MIN));
    double l2 = log((double)fmaxf(above, FLT_MIN));
    double curve = l0 - 2.0 * l1 + l2;
    if (curve >= 0.0 || !isfinite(curve)) return 0.0;
    return fmin(fmax(0.5 * (l0 - l2) / curve, -0.5), 0.5);
}

// Each pixel's depth, µm, along the planes' z, `z`; its confidence; and where it is sharpest,
// in planes: `depth::Peaks::depths`. Those that peak at the first or last plane are counted
// in `edge`.
extern "C" __global__ void depths(const unsigned short* best, const float* top,
                                  const float* below, const float* above, const float* floor_,
                                  const double* z, unsigned int planes, double least,
                                  float* depth, float* confidence, float* plane,
                                  unsigned int* edge, unsigned int n) {
    unsigned int i = blockIdx.x * blockDim.x + threadIdx.x;
    if (i >= n) return;
    unsigned int m = best[i];
    double c = top[i] > 0.0f ? 1.0 - (double)floor_[i] / (double)top[i] : 0.0;
    confidence[i] = (float)c;
    bool inside = m > 0 && m + 1 < planes;
    if (!inside) atomicAdd(edge, 1u);
    double refined = inside ? gaussian_peak(below[i], top[i], above[i]) : 0.0;
    if (inside && c >= least) {
        double step = refined > 0.0 ? z[m + 1] - z[m] : z[m] - z[m - 1];
        depth[i] = (float)(z[m] + refined * step);
        plane[i] = (float)((double)m + refined);
    } else {
        depth[i] = __int_as_float(0x7fc00000);
        plane[i] = (float)m;
    }
}

// Plane `k`, in colour, into the all-in-focus sums, three a pixel, by its weight at each
// pixel's plane: `depth::blend`.
extern "C" __global__ void blend(const unsigned char* rgb, const float* plane, float* sums,
                                 unsigned int n, unsigned int k) {
    unsigned int i = blockIdx.x * blockDim.x + threadIdx.x;
    if (i >= n) return;
    float w = fmaxf(1.0f - fabsf((float)k - plane[i]), 0.0f);
    if (w > 0.0f) {
        for (int c = 0; c < 3; ++c) {
            sums[3 * (unsigned long long)i + c] += w * (float)rgb[3 * (unsigned long long)i + c];
        }
    }
}

// The picture from its sums: each rounded, half away from 0, and held to 8 bits: `depth::picture`.
extern "C" __global__ void picture(const float* sums, unsigned char* out, unsigned int n) {
    unsigned int i = blockIdx.x * blockDim.x + threadIdx.x;
    if (i >= n) return;
    out[i] = (unsigned char)fminf(fmaxf(roundf(sums[i]), 0.0f), 255.0f);
}
