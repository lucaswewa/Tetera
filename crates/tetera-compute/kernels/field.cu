// The field the sensor sees (P1.12a, ADR-0016): the GPU twin of `tetera-sim`'s `optics`.
// A depth group's tiles, resampled into the sensor's pixels as the share of the light they let
// through in red, green and blue; blurred along rows, then along columns, each colour's
// optical density put into its sum of the groups; then lit. The same order of operations as
// the CPU. Blurring the light, not the stains, keeps the light a frame lets through as it
// focuses.
// A section that isn't flat (P3.05a) is blurred once for each of the frame's levels, and
// each pixel takes its share of each, by its height on the section's surface.

// A level's weight at a pixel `height` µm high, the level `level` µm high and `inv_step` the
// levels a µm: its hat, the lowest level's held at 1 below it and the highest's above it. As
// `tetera-sim`'s `levels::weight`.
__device__ __forceinline__ float level_weight(
    float height, float level, float inv_step, int lowest, int highest)
{
    float t = (height - level) * inv_step;
    if ((t < 0.0f && lowest) || (t > 0.0f && highest)) {
        t = 0.0f;
    }
    return fmaxf(1.0f - fabsf(t), 0.0f);
}

// Each sensor pixel's height on the section's surface, µm: where its middle looks at the
// middle of its row's exposure, as `tetera-sim`'s `levels::heights`. The surface's tilt is
// µm a µm, its bow's width µm, and `at_pivot` its bow's share at the pivot. The frame's
// centre comes from the pivot and from the bow's centre, as the host takes them in double;
// the rest is in float, which a GPU without fast doubles takes many times as fast. A place
// 100 mm from the pivot is then within 0.008 µm, and its height within 2e-4 µm.
extern "C" __global__ void field_heights(
    float* out, int width, int height,
    float pixel, float sin_a, float cos_a, float vx, float vy, float line_time,
    float exposure, float from_pivot_x, float from_pivot_y, float from_bow_x,
    float from_bow_y, float tilt_x, float tilt_y, float bow, float bow_width, float at_pivot)
{
    int col = blockIdx.x * blockDim.x + threadIdx.x;
    int row = blockIdx.y * blockDim.y + threadIdx.y;
    if (col >= width || row >= height) {
        return;
    }
    float u = ((float)col + 0.5f - (float)width * 0.5f) * pixel;
    float v = ((float)row + 0.5f - (float)height * 0.5f) * pixel;
    float t = (float)row * line_time + 0.5f * exposure;
    // The pixel's place from the frame's centre.
    float ox = u * cos_a - v * sin_a + vx * t;
    float oy = u * sin_a + v * cos_a + vy * t;
    float dx = from_bow_x + ox, dy = from_bow_y + oy;
    float bump = expf(-(dx * dx + dy * dy) / (2.0f * bow_width * bow_width));
    out[row * width + col] =
        tilt_x * (from_pivot_x + ox) + tilt_y * (from_pivot_y + oy) + bow * (bump - at_pivot);
}

// A half's bits as a float, by PTX, so NVRTC needs no header.
__device__ float from_half(unsigned short h)
{
    float f;
    asm("cvt.f32.f16 %0, %1;" : "=f"(f) : "h"(h));
    return f;
}

// Both stains of the grid's level pixel (c, r), held within the grid, from its tile: one
// 32-bit load of the two halves. (off_x, off_y) is the grid's first pixel within its first
// tile, so the tile and the pixel within it come by shifts and masks.
__device__ __forceinline__ void texel(
    const unsigned long long* tiles, int columns, int off_x, int off_y, int gw, int gh,
    int c, int r, float* h, float* e)
{
    c = c < 0 ? 0 : (c > gw - 1 ? gw - 1 : c);
    r = r < 0 ? 0 : (r > gh - 1 ? gh - 1 : r);
    int lx = off_x + c, ly = off_y + r;
    const unsigned int* tile = (const unsigned int*)tiles[(ly >> 8) * columns + (lx >> 8)];
    unsigned int pair = tile[((ly & 255) << 8) + (lx & 255)];
    *h = from_half((unsigned short)(pair & 0xffffu));
    *e = from_half((unsigned short)(pair >> 16));
}

// Each sensor pixel's share of the light in red, green and blue, from its stains bilinear from
// the grid of tiles by Beer–Lambert, averaged along its row's path during its exposure. Pixel (col, row) starts at (ax + col·bx + row·cx, ay + col·by +
// row·cy) on the grid, in its pixels, the map worked out on the host in double precision,
// the rolling shutter's delay in its row terms; the path's samples are single-precision steps
// from there.
extern "C" __global__ void field_resample(
    float* out_r, float* out_g, float* out_b,
    const unsigned long long* tiles, int columns, int off_x, int off_y, int gw, int gh,
    double ax, double bx, double cx, double ay, double by, double cy,
    float step_x, float step_y, int width, int height, int samples)
{
    int col = blockIdx.x * blockDim.x + threadIdx.x;
    int row = blockIdx.y * blockDim.y + threadIdx.y;
    if (col >= width || row >= height) {
        return;
    }
    double gx = ax + (double)col * bx + (double)row * cx;
    double gy = ay + (double)col * by + (double)row * cy;
    double fbx = floor(gx), fby = floor(gy);
    int ibx = (int)fbx, iby = (int)fby;
    float rx = (float)(gx - fbx), ry = (float)(gy - fby);
    const float hv[3] = {0.650f, 0.704f, 0.286f};
    const float ev[3] = {0.072f, 0.990f, 0.105f};
    float sum[3] = {0.0f, 0.0f, 0.0f};
    for (int k = 0; k < samples; k++) {
        float fx = rx + ((float)k + 0.5f) * step_x;
        float fy = ry + ((float)k + 0.5f) * step_y;
        float flx = floorf(fx), fly = floorf(fy);
        int i = ibx + (int)flx, j = iby + (int)fly;
        float tx = fx - flx, ty = fy - fly;
        float ah, ae, bh, be, ch, ce, dh, de;
        texel(tiles, columns, off_x, off_y, gw, gh, i, j, &ah, &ae);
        texel(tiles, columns, off_x, off_y, gw, gh, i + 1, j, &bh, &be);
        texel(tiles, columns, off_x, off_y, gw, gh, i, j + 1, &ch, &ce);
        texel(tiles, columns, off_x, off_y, gw, gh, i + 1, j + 1, &dh, &de);
        float top = ah + tx * (bh - ah);
        float bottom = ch + tx * (dh - ch);
        float h = top + ty * (bottom - top);
        top = ae + tx * (be - ae);
        bottom = ce + tx * (de - ce);
        float e = top + ty * (bottom - top);
        for (int c = 0; c < 3; c++) {
            sum[c] += powf(10.0f, -(h * hv[c] + e * ev[c]));
        }
    }
    out_r[row * width + col] = sum[0] / (float)samples;
    out_g[row * width + col] = sum[1] / (float)samples;
    out_b[row * width + col] = sum[2] / (float)samples;
}

// The optical density of a share of the light, blurred: held above 0 for the logarithm, as
// `tetera-sim`'s `optics::density`.
__device__ __forceinline__ float density(float light)
{
    return -log10f(fmaxf(light, 1.17549435e-38f));
}

// A blur along rows of each colour's light: out = in ⊛ weights, held at the edges.
extern "C" __global__ void field_blur_rows(
    float* out_r, float* out_g, float* out_b,
    const float* in_r, const float* in_g, const float* in_b,
    int width, int height, const float* weights, int radius)
{
    int col = blockIdx.x * blockDim.x + threadIdx.x;
    int row = blockIdx.y * blockDim.y + threadIdx.y;
    if (col >= width || row >= height) {
        return;
    }
    float r = 0.0f, g = 0.0f, b = 0.0f;
    for (int i = 0; i <= 2 * radius; i++) {
        int c = col + i - radius;
        c = c < 0 ? 0 : (c > width - 1 ? width - 1 : c);
        float w = weights[i];
        r += w * in_r[row * width + c];
        g += w * in_g[row * width + c];
        b += w * in_b[row * width + c];
    }
    out_r[row * width + col] = r;
    out_g[row * width + col] = g;
    out_b[row * width + col] = b;
}

// Each colour's blurred light, its optical density put into the colour's sum of the groups:
// written for the first group, added for each later one. If `weighted`, each pixel's density
// is weighed by its level's weight at its height first.
__device__ __forceinline__ void field_put(
    float* sum_r, float* sum_g, float* sum_b, int at, float r, float g, float b,
    int accumulate, const float* heights, int weighted, float level, float inv_step,
    int lowest, int highest)
{
    float w = weighted ? level_weight(heights[at], level, inv_step, lowest, highest) : 1.0f;
    float dr = density(r), dg = density(g), db = density(b);
    if (weighted) {
        dr = w * dr;
        dg = w * dg;
        db = w * db;
    }
    if (accumulate) {
        sum_r[at] += dr;
        sum_g[at] += dg;
        sum_b[at] += db;
    } else {
        sum_r[at] = dr;
        sum_g[at] = dg;
        sum_b[at] = db;
    }
}

// A blur along columns of each colour's light, its density put into the sums.
extern "C" __global__ void field_blur_cols(
    float* sum_r, float* sum_g, float* sum_b,
    const float* in_r, const float* in_g, const float* in_b,
    int width, int height, const float* weights, int radius, int accumulate,
    const float* heights, int weighted, float level, float inv_step, int lowest, int highest)
{
    int col = blockIdx.x * blockDim.x + threadIdx.x;
    int row = blockIdx.y * blockDim.y + threadIdx.y;
    if (col >= width || row >= height) {
        return;
    }
    float r = 0.0f, g = 0.0f, b = 0.0f;
    for (int i = 0; i <= 2 * radius; i++) {
        int y = row + i - radius;
        y = y < 0 ? 0 : (y > height - 1 ? height - 1 : y);
        float w = weights[i];
        r += w * in_r[y * width + col];
        g += w * in_g[y * width + col];
        b += w * in_b[y * width + col];
    }
    field_put(sum_r, sum_g, sum_b, row * width + col, r, g, b, accumulate, heights, weighted,
        level, inv_step, lowest, highest);
}

// The same blur along rows, a block's row of 256 and its halo first read into shared memory.
// Launched with 256 threads a block, a block a row segment, and 3 · (256 + 2 · radius) floats
// of shared memory. It sums in the same order as the global one.
extern "C" __global__ void field_blur_rows_shared(
    float* out_r, float* out_g, float* out_b,
    const float* in_r, const float* in_g, const float* in_b,
    int width, int height, const float* weights, int radius)
{
    extern __shared__ float shared[];
    int span = 256 + 2 * radius;
    float* sr = shared;
    float* sg = shared + span;
    float* sb = shared + 2 * span;
    int row = blockIdx.y, x0 = blockIdx.x * 256;
    for (int i = threadIdx.x; i < span; i += 256) {
        int c = x0 + i - radius;
        c = c < 0 ? 0 : (c > width - 1 ? width - 1 : c);
        sr[i] = in_r[row * width + c];
        sg[i] = in_g[row * width + c];
        sb[i] = in_b[row * width + c];
    }
    __syncthreads();
    int col = x0 + threadIdx.x;
    if (col >= width || row >= height) {
        return;
    }
    float r = 0.0f, g = 0.0f, b = 0.0f;
    for (int i = 0; i <= 2 * radius; i++) {
        float w = weights[i];
        r += w * sr[threadIdx.x + i];
        g += w * sg[threadIdx.x + i];
        b += w * sb[threadIdx.x + i];
    }
    out_r[row * width + col] = r;
    out_g[row * width + col] = g;
    out_b[row * width + col] = b;
}

// The same blur along columns, a block's 32 × 8 and its halo first read into shared memory.
// Launched with 32 × 8 threads a block and 3 · 32 · (8 + 2 · radius) floats of shared memory.
extern "C" __global__ void field_blur_cols_shared(
    float* sum_r, float* sum_g, float* sum_b,
    const float* in_r, const float* in_g, const float* in_b,
    int width, int height, const float* weights, int radius, int accumulate,
    const float* heights, int weighted, float level, float inv_step, int lowest, int highest)
{
    extern __shared__ float shared[];
    int span = 8 + 2 * radius;
    float* sr = shared;
    float* sg = shared + span * 32;
    float* sb = shared + 2 * span * 32;
    int tx = threadIdx.x, ty = threadIdx.y;
    int col = blockIdx.x * 32 + tx, row0 = blockIdx.y * 8;
    int c = col > width - 1 ? width - 1 : col;
    for (int i = ty; i < span; i += 8) {
        int y = row0 + i - radius;
        y = y < 0 ? 0 : (y > height - 1 ? height - 1 : y);
        sr[i * 32 + tx] = in_r[y * width + c];
        sg[i * 32 + tx] = in_g[y * width + c];
        sb[i * 32 + tx] = in_b[y * width + c];
    }
    __syncthreads();
    int row = row0 + ty;
    if (col >= width || row >= height) {
        return;
    }
    float r = 0.0f, g = 0.0f, b = 0.0f;
    for (int i = 0; i <= 2 * radius; i++) {
        float w = weights[i];
        r += w * sr[(ty + i) * 32 + tx];
        g += w * sg[(ty + i) * 32 + tx];
        b += w * sb[(ty + i) * 32 + tx];
    }
    field_put(sum_r, sum_g, sum_b, row * width + col, r, g, b, accumulate, heights, weighted,
        level, inv_step, lowest, highest);
}

// Each pixel lit through the groups' optical density in red, green and blue: irradiance in red,
// green and blue, three to a pixel.
extern "C" __global__ void field_light(
    float* rgb, const float* sum_r, const float* sum_g, const float* sum_b, int width, int height,
    float intensity, float unevenness, float vignetting, float wr, float wg, float wb)
{
    int col = blockIdx.x * blockDim.x + threadIdx.x;
    int row = blockIdx.y * blockDim.y + threadIdx.y;
    if (col >= width || row >= height) {
        return;
    }
    float u = ((float)col + 0.5f) / (float)width * 2.0f - 1.0f;
    float v = ((float)row + 0.5f) / (float)height * 2.0f - 1.0f;
    float uneven = 1.0f + unevenness * (0.6f * u - 0.3f * v + 0.1f * u * v);
    float vignette = 1.0f - vignetting * (u * u + v * v) / 2.0f;
    float k = intensity * uneven * vignette;
    float od[3] = {sum_r[row * width + col], sum_g[row * width + col], sum_b[row * width + col]};
    float warmth[3] = {wr, wg, wb};
    for (int c = 0; c < 3; c++) {
        rgb[3 * (row * width + col) + c] = k * warmth[c] * powf(10.0f, -od[c]);
    }
}
