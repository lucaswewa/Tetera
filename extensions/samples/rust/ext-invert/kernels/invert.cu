// `samples.invert` on the GPU (P2.03c): each sample, the maximum less it, as the CPU's path
// does: saturating at 0 for integers, plain for floats. One thread a sample; the input's and
// the output's rows each their pitch apart, in bytes.

__device__ unsigned char inverted(unsigned char maximum, unsigned char v) {
    return v > maximum ? 0 : maximum - v;
}

__device__ unsigned short inverted(unsigned short maximum, unsigned short v) {
    return v > maximum ? 0 : maximum - v;
}

__device__ float inverted(float maximum, float v) {
    return maximum - v;
}

// `row` samples in each of `height` rows.
template <typename T>
__device__ void invert(const char* in, unsigned long long in_pitch, char* out,
                       unsigned long long out_pitch, unsigned int row, unsigned int height,
                       T maximum) {
    unsigned int x = blockIdx.x * blockDim.x + threadIdx.x;
    unsigned int y = blockIdx.y * blockDim.y + threadIdx.y;
    if (x >= row || y >= height) {
        return;
    }
    const T* from = (const T*)(in + y * in_pitch);
    T* to = (T*)(out + y * out_pitch);
    to[x] = inverted(maximum, from[x]);
}

extern "C" __global__ void invert_u8(const char* in, unsigned long long in_pitch, char* out,
                                     unsigned long long out_pitch, unsigned int row,
                                     unsigned int height, unsigned int maximum) {
    invert<unsigned char>(in, in_pitch, out, out_pitch, row, height, (unsigned char)maximum);
}

extern "C" __global__ void invert_u16(const char* in, unsigned long long in_pitch, char* out,
                                      unsigned long long out_pitch, unsigned int row,
                                      unsigned int height, unsigned int maximum) {
    invert<unsigned short>(in, in_pitch, out, out_pitch, row, height, (unsigned short)maximum);
}

extern "C" __global__ void invert_f32(const char* in, unsigned long long in_pitch, char* out,
                                      unsigned long long out_pitch, unsigned int row,
                                      unsigned int height, float maximum) {
    invert<float>(in, in_pitch, out, out_pitch, row, height, maximum);
}
