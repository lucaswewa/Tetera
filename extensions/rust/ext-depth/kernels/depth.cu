// Depth from focus on the GPU (P3.06b): the twins of `src/focus.rs` and `src/depth.rs`, one
// thread a pixel or a column's band of rows. Each does the CPU's arithmetic in the
// CPU's order, and `build.rs` compiles them without fused multiply-adds, so that their floats
// are the CPU's: the measure and the peaks bit for bit; the depths but for the last bit of a
// logarithm, and the picture so but for a level where that moves a weight across a rounding.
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

// A measure, at least 0, in the window's fixed point, 2^-40 a unit: `focus::fixed`. The
// product is exact, and the conversion drops what is under a unit, as the CPU's.
__device__ long long fixed(float value) { return (long long)(value * 1099511627776.0f); }

// The float nearest a fixed-point sum: `focus::unfixed`.
__device__ float unfixed(long long sum) { return (float)sum * (1.0f / 1099511627776.0f); }

// The side of a tile the transpose moves through shared memory.
#define TILE 32

// `in`, `width` × `height`, transposed into `out`, `height` × `width`, a 32 × 32 tile a
// block, through shared memory, so that its reads and its writes are each along a row. The
// window's sum across the rows is its sum down the columns of the measure transposed: the
// sums are exact, so the same in either direction, and down the columns the GPU's threads
// read side by side.
extern "C" __global__ void transpose(const float* in, float* out, unsigned int width,
                                     unsigned int height) {
    __shared__ float tile[TILE][TILE + 1];
    unsigned int x = blockIdx.x * TILE + threadIdx.x, y0 = blockIdx.y * TILE;
    for (unsigned int j = threadIdx.y; j < TILE; j += blockDim.y) {
        unsigned int y = y0 + j;
        if (x < width && y < height) tile[j][threadIdx.x] = in[(unsigned long long)y * width + x];
    }
    __syncthreads();
    // Out's column is in's row, and its row in's column.
    unsigned int column = y0 + threadIdx.x, row0 = blockIdx.x * TILE;
    for (unsigned int j = threadIdx.y; j < TILE; j += blockDim.y) {
        unsigned int row = row0 + j;
        if (column < height && row < width) {
            out[(unsigned long long)row * height + column] = tile[threadIdx.x][j];
        }
    }
}

// Down each column, the sum of `values` over `radius` rows either side, cut to the frame:
// `focus::window_sum`'s sum down the columns, and, of the measure transposed, its sum across
// the rows, `focus::running`. One thread a column in a band of `band` rows, its running sum in
// fixed point, exact, so the same as the CPU's in its own order.
extern "C" __global__ void window_down(const float* values, float* out, unsigned int width,
                                       unsigned int height, unsigned int radius,
                                       unsigned int band) {
    unsigned long long t = (unsigned long long)blockIdx.x * blockDim.x + threadIdx.x;
    unsigned long long bands = (height + band - 1) / band;
    if (t >= (unsigned long long)width * bands) return;
    unsigned int x = (unsigned int)(t % width), y0 = (unsigned int)(t / width) * band;
    unsigned int y1 = min(y0 + band, height);
    unsigned int top = y0 >= radius ? y0 - radius : 0;
    unsigned int bottom = min(y0 + radius, height - 1);
    long long sum = 0;
    for (unsigned int y = top; y <= bottom; ++y) sum += fixed(values[(unsigned long long)y * width + x]);
    for (unsigned int y = y0; y < y1; ++y) {
        out[(unsigned long long)y * width + x] = unfixed(sum);
        if ((unsigned long long)y + radius + 1 < height) {
            sum += fixed(values[((unsigned long long)y + radius + 1) * width + x]);
        }
        if (y >= radius) sum -= fixed(values[(unsigned long long)(y - radius) * width + x]);
    }
}

// A pixel's colour, three bytes, from `from` to `to`.
__device__ void copy_colour(const unsigned char* from, unsigned char* to) {
    for (int c = 0; c < 3; ++c) to[c] = from[c];
}

// Plane `k`'s measures and colour, `rgb`, added to the peaks, given the plane before's,
// `before` and `rgb_before` (the plane's own for the first): `depth::Peaks::add`. A pixel's
// colours, nine bytes, are its colour at the plane before its peak's, at it, and after.
extern "C" __global__ void add_plane(const float* measure, const float* before,
                                     const unsigned char* rgb, const unsigned char* rgb_before,
                                     unsigned short* best, float* top, float* below,
                                     float* above, float* floor_, unsigned char* colours,
                                     unsigned int n, unsigned int k) {
    unsigned int i = blockIdx.x * blockDim.x + threadIdx.x;
    if (i >= n) return;
    // Each read and written only where it is needed: the kernel is bound by memory.
    float f = measure[i];
    const unsigned char* c = rgb + 3 * (unsigned long long)i;
    unsigned char* kept = colours + 9 * (unsigned long long)i;
    if (k == 0 || f < floor_[i]) floor_[i] = f;
    if (k == 0) {
        top[i] = f;
        copy_colour(c, kept + 3);
    } else if (f > top[i]) {
        best[i] = (unsigned short)k;
        top[i] = f;
        below[i] = before[i];
        copy_colour(rgb_before + 3 * (unsigned long long)i, kept);
        copy_colour(c, kept + 3);
    } else if (k == (unsigned int)best[i] + 1) {
        above[i] = f;
        copy_colour(c, kept + 6);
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

// Each pixel's depth, µm, along the planes' z, `z`; its confidence; and its colour all in
// focus, blended from its colours by their planes' weights at where it is sharpest:
// `depth::Peaks::depths` and `depth::Peaks::picture`. Those that peak at the first or last
// plane are counted in `edge`.
extern "C" __global__ void depths(const unsigned short* best, const float* top,
                                  const float* below, const float* above, const float* floor_,
                                  const unsigned char* colours, const double* z,
                                  unsigned int planes, double least, float* depth,
                                  float* confidence, unsigned char* picture, unsigned int* edge,
                                  unsigned int n) {
    unsigned int i = blockIdx.x * blockDim.x + threadIdx.x;
    if (i >= n) return;
    unsigned int m = best[i];
    double c = top[i] > 0.0f ? 1.0 - (double)floor_[i] / (double)top[i] : 0.0;
    confidence[i] = (float)c;
    bool inside = m > 0 && m + 1 < planes;
    if (!inside) atomicAdd(edge, 1u);
    double refined = inside ? gaussian_peak(below[i], top[i], above[i]) : 0.0;
    float plane;
    if (inside && c >= least) {
        double step = refined > 0.0 ? z[m + 1] - z[m] : z[m] - z[m - 1];
        depth[i] = (float)(z[m] + refined * step);
        plane = (float)((double)m + refined);
    } else {
        depth[i] = __int_as_float(0x7fc00000);
        plane = (float)m;
    }
    // The planes before the peak's, it, and after, each by its weight, in that order: as
    // every plane in turn, since no other weighs anything.
    const unsigned char* kept = colours + 9 * (unsigned long long)i;
    float sum[3] = {0.0f, 0.0f, 0.0f};
    for (unsigned int j = 0; j < 3; ++j) {
        if (m + j == 0 || m + j - 1 >= planes) continue;
        float w = fmaxf(1.0f - fabsf((float)(m + j - 1) - plane), 0.0f);
        if (w > 0.0f) {
            for (int s = 0; s < 3; ++s) sum[s] += w * (float)kept[3 * j + s];
        }
    }
    for (int s = 0; s < 3; ++s) {
        picture[3 * (unsigned long long)i + s] =
            (unsigned char)fminf(fmaxf(roundf(sum[s]), 0.0f), 255.0f);
    }
}
