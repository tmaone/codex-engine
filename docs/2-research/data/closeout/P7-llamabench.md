load_backend: loaded BLAS backend from /opt/homebrew/Cellar/ggml/1.3.0/libexec/libggml-blas.so
ggml_metal_has_tensor: tensor API disabled for pre-M5 and pre-A19 devices
ggml_metal_library_init: using embedded metal library
ggml_metal_library_compile_all: compiled 'fa_aux' library in 0.092 sec
ggml_metal_library_compile_all: compiled 'fa_f8_e4m3' library in 0.091 sec
ggml_metal_library_compile_all: compiled 'fa_f16' library in 0.099 sec
ggml_metal_library_compile_all: compiled 'fa_f32' library in 0.069 sec
ggml_metal_library_compile_all: compiled 'fa_q4_0' library in 0.096 sec
ggml_metal_library_compile_all: compiled 'fa_q4_1' library in 0.068 sec
ggml_metal_library_compile_all: compiled 'fa_q5_0' library in 0.088 sec
ggml_metal_library_compile_all: compiled 'fa_q5_1' library in 0.093 sec
ggml_metal_library_compile_all: compiled 'fa_q8_0' library in 0.090 sec
ggml_metal_library_compile_all: compiled 'fa_tensor' library in 0.008 sec
ggml_metal_library_compile_all: compiled 'fa_vec_f8_e4m3' library in 0.060 sec
ggml_metal_library_compile_all: compiled 'fa_vec_f16' library in 0.037 sec
ggml_metal_library_compile_all: compiled 'fa_vec_f32' library in 0.038 sec
ggml_metal_library_compile_all: compiled 'fa_vec_q4_0' library in 0.059 sec
ggml_metal_library_compile_all: compiled 'fa_vec_q4_1' library in 0.026 sec
ggml_metal_library_compile_all: compiled 'fa_vec_q5_0' library in 0.053 sec
ggml_metal_library_compile_all: compiled 'fa_vec_q5_1' library in 0.066 sec
ggml_metal_library_compile_all: compiled 'fa_vec_q8_0' library in 0.048 sec
ggml_metal_library_compile_all: compiled 'mul_mv' library in 0.043 sec
ggml_metal_library_compile_all: compiled 'mul_mv_mma' library in 0.087 sec
ggml_metal_library_compile_all: compiled 'mul_mm' library in 0.079 sec
ggml_metal_library_compile_all: compiled 'mul_mm_tensor' library in 0.043 sec
ggml_metal_library_compile_all: compiled 'quantize' library in 0.020 sec
ggml_metal_library_compile_all: compiled 'softmax' library in 0.011 sec
ggml_metal_library_compile_all: compiled 'norm' library in 0.096 sec
ggml_metal_library_compile_all: compiled 'unary' library in 0.015 sec
ggml_metal_library_compile_all: compiled 'binbcast' library in 0.017 sec
ggml_metal_library_compile_all: compiled 'reduce' library in 0.099 sec
ggml_metal_library_compile_all: compiled 'tri' library in 0.016 sec
ggml_metal_library_compile_all: compiled 'ssm' library in 0.087 sec
ggml_metal_library_compile_all: compiled 'wkv' library in 0.060 sec
ggml_metal_library_compile_all: compiled 'gated_delta_net' library in 0.087 sec
ggml_metal_library_compile_all: compiled 'solve_tri' library in 0.016 sec
ggml_metal_library_compile_all: compiled 'rope' library in 0.093 sec
ggml_metal_library_compile_all: compiled 'conv' library in 0.018 sec
ggml_metal_library_compile_all: compiled 'upscale' library in 0.016 sec
ggml_metal_library_compile_all: compiled 'argsort' library in 0.091 sec
ggml_metal_library_compile_all: compiled 'pool' library in 0.015 sec
ggml_metal_library_compile_all: compiled 'misc' library in 0.093 sec
ggml_metal_library_compile_all: loaded 39 libraries from embedded data in 0.100 sec (max single = 0.099 sec)
ggml_metal_rsets_init: creating a residency set collection (keep_alive = 180 s)
ggml_metal_device_init: GPU name:   MTL0 (Apple M1)
ggml_metal_device_init: GPU family: MTLGPUFamilyApple7  (1007)
ggml_metal_device_init: GPU family: MTLGPUFamilyMetal4  (5002)
ggml_metal_device_init: simdgroup reduction   = true
ggml_metal_device_init: simdgroup matrix mul. = true
ggml_metal_device_init: has unified memory    = true
ggml_metal_device_init: has bfloat            = true
ggml_metal_device_init: has tensor            = false
ggml_metal_device_init: use residency sets    = true
ggml_metal_device_init: use shared buffers    = true
ggml_metal_device_init: recommendedMaxWorkingSetSize  = 12713.12 MB
load_backend: loaded MTL backend from /opt/homebrew/Cellar/ggml/1.3.0/libexec/libggml-metal.so
load_backend: loaded CPU backend from /opt/homebrew/Cellar/ggml/1.3.0/libexec/libggml-cpu-apple_m1.so
| model                          |       size |     params | backend    | threads |            test |                  t/s |
| ------------------------------ | ---------: | ---------: | ---------- | ------: | --------------: | -------------------: |
| qwen35 0.8B Q4_K - Medium      | 497.39 MiB |   752.39 M | BLAS,MTL   |       4 |             pp6 |        82.52 ± 22.88 |
| qwen35 0.8B Q4_K - Medium      | 497.39 MiB |   752.39 M | BLAS,MTL   |       4 |           tg200 |         21.31 ± 0.41 |
| qwen35 0.8B Q4_K - Medium      | 497.39 MiB |   752.39 M | BLAS,MTL   |       4 |             pp6 |        95.76 ± 13.42 |
| qwen35 0.8B Q4_K - Medium      | 497.39 MiB |   752.39 M | BLAS,MTL   |       4 |           tg200 |         28.33 ± 0.78 |

build: 7b923e60a (13368)

## attributed single-placement invocations (same window, 22:47)

| qwen35 0.8B Q4_K - Medium      | 497.39 MiB |   752.39 M | BLAS,MTL   |       4 |             pp6 |        84.16 ± 12.40 |
| qwen35 0.8B Q4_K - Medium      | 497.39 MiB |   752.39 M | BLAS,MTL   |       4 |           tg200 |         21.10 ± 0.77 |
| qwen35 0.8B Q4_K - Medium      | 497.39 MiB |   752.39 M | BLAS,MTL   |       4 |             pp6 |         99.25 ± 6.54 |
| qwen35 0.8B Q4_K - Medium      | 497.39 MiB |   752.39 M | BLAS,MTL   |       4 |           tg200 |         27.73 ± 0.40 |
