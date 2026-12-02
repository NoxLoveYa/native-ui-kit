
#### femtovg-wgpu, scale 100%

| surfaces | lens | UI p95 ms | UI p99 ms | CPU cores | GPU 3D % | private MB | WS MB | GPU dedicated MB | frames shown % | interval p95 ms | lens GPU us (per lens / pass) | compile overlap |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0 | off | 0.85 | 1.07 | 0.085 | 1.46 | 232 | 131 | 149 | 100.00 | 17.08 | n/a / n/a | no |
| 0 | on | 1.01 | 1.27 | 0.064 | 1.83 | 248 | 144 | 149 | 100.00 | 17.11 | n/a / n/a | no |
| 1 | off | 0.93 | 1.12 | 0.096 | 1.38 | 241 | 138 | 149 | 100.00 | 17.08 | n/a / n/a | no |
| 1 | on | 1.27 | 1.55 | 0.080 | 1.75 | 318 | 151 | 213 | 100.00 | 17.18 | n/a / n/a | no |
| 3 | off | 1.12 | 1.36 | 0.112 | 1.82 | 246 | 144 | 149 | 100.00 | 17.07 | n/a / n/a | no |
| 3 | on | 1.35 | 1.67 | 0.117 | 2.66 | 319 | 155 | 213 | 100.00 | 17.13 | n/a / n/a | no |
| 6 | off | 2.10 | 2.53 | 0.115 | 2.70 | 252 | 151 | 149 | 100.00 | 17.44 | n/a / n/a | no |
| 6 | on | 1.79 | 2.27 | 0.132 | 3.01 | 330 | 163 | 213 | 100.00 | 17.28 | n/a / n/a | no |
| 12 | off | 1.83 | 2.39 | 0.134 | 3.79 | 265 | 164 | 149 | 100.00 | 17.18 | n/a / n/a | no |
| 12 | on | 2.20 | 2.80 | 0.147 | 4.22 | 344 | 179 | 213 | 100.00 | 17.29 | n/a / n/a | no |

Fit over N (lens off): GPU 3D +0.209 pp per surface = **0.035 ms GPU per regular 320x240 surface per frame** (60 fps); UI p95 +0.094 ms per surface; CPU +0.0038 cores per surface.
Lens A/B (N=0): GPU 3D +0.37 pp = 0.020 ms per lens (3 lenses); UI p95 +0.16 ms; private +15.7 MB; GPU dedicated +0.0 MB.
3 surfaces + 3 lenses vs baseline: UI p95 +0.50 ms, GPU 3D +1.21 pp, CPU +0.032 cores.

#### femtovg-wgpu, scale 150%

| surfaces | lens | UI p95 ms | UI p99 ms | CPU cores | GPU 3D % | private MB | WS MB | GPU dedicated MB | frames shown % | interval p95 ms | lens GPU us (per lens / pass) | compile overlap |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0 | off | 9.83 | 11.71 | 0.236 | 2.89 | 567 | 148 | 295 | 99.83 | 22.38 | n/a / n/a | yes |
| 0 | on | 10.25 | 11.74 | 0.241 | 3.25 | 580 | 163 | 292 | 99.91 | 22.02 | n/a / n/a | yes |
| 3 | off | 13.13 | 15.27 | 0.216 | 3.75 | 411 | 55 | 356 | 99.87 | 22.66 | n/a / n/a | yes |
| 3 | on | 10.17 | 11.55 | 0.281 | 4.17 | 650 | 178 | 357 | 100.00 | 19.06 | n/a / n/a | yes |
Lens A/B (N=0): GPU 3D +0.36 pp = 0.020 ms per lens (3 lenses); UI p95 +0.42 ms; private +12.7 MB; GPU dedicated -3.6 MB.
3 surfaces + 3 lenses vs baseline: UI p95 +0.34 ms, GPU 3D +1.28 pp, CPU +0.045 cores.

#### skia, scale 100%

| surfaces | lens | UI p95 ms | UI p99 ms | CPU cores | GPU 3D % | private MB | WS MB | GPU dedicated MB | frames shown % | interval p95 ms | lens GPU us (per lens / pass) | compile overlap |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| 0 | off | 0.77 | 0.98 | 0.090 | 1.33 | 318 | 39 | 229 | 100.00 | 17.15 | n/a / n/a | yes |
| 0 | on | 1.19 | 1.49 | 0.127 | 1.72 | 366 | 152 | 261 | 100.00 | 17.15 | n/a / n/a | yes |
| 1 | off | 0.84 | 1.01 | 0.082 | 1.15 | 319 | 139 | 229 | 100.00 | 17.09 | n/a / n/a | no |
| 1 | on | 1.11 | 1.37 | 0.114 | 1.37 | 364 | 151 | 261 | 100.00 | 17.09 | n/a / n/a | no |
| 3 | off | 1.01 | 1.23 | 0.072 | 1.31 | 320 | 138 | 229 | 100.00 | 17.14 | n/a / n/a | no |
| 3 | on | 1.26 | 1.63 | 0.096 | 2.03 | 367 | 154 | 261 | 100.00 | 17.17 | n/a / n/a | yes |
| 6 | off | 1.31 | 1.60 | 0.137 | 1.61 | 318 | 38 | 229 | 100.00 | 17.13 | n/a / n/a | yes |
| 6 | on | 1.60 | 1.92 | 0.105 | 2.11 | 369 | 155 | 261 | 100.00 | 17.23 | n/a / n/a | yes |
| 12 | off | 2.19 | 2.67 | 0.169 | 2.55 | 320 | 139 | 229 | 100.00 | 17.39 | n/a / n/a | yes |
| 12 | on | 2.65 | 3.20 | 0.185 | 3.05 | 370 | 157 | 261 | 99.69 | 17.65 | n/a / n/a | yes |

Fit over N (lens off): GPU 3D +0.111 pp per surface = **0.019 ms GPU per regular 320x240 surface per frame** (60 fps); UI p95 +0.118 ms per surface; CPU +0.0079 cores per surface.
Lens A/B (N=0): GPU 3D +0.39 pp = 0.022 ms per lens (3 lenses); UI p95 +0.41 ms; private +47.8 MB; GPU dedicated +32.0 MB.
3 surfaces + 3 lenses vs baseline: UI p95 +0.49 ms, GPU 3D +0.70 pp, CPU +0.007 cores.

#### Panel scene (idle / S-B-like)

| run | CPU cores | GPU 3D % | private MB | WS MB | compile overlap |
|---|---|---|---|---|---|

#### Fallback build (no lens pass)

| run | UI p95 ms | CPU cores | GPU 3D % | private MB | frames shown % | compile overlap |
|---|---|---|---|---|---|---|
