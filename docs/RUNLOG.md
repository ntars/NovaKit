2026-11-29T13:05Z C0.1 PASS env-setup gate=green commit=2b59e0d
2026-11-29T13:12Z C0.2 PASS contracts+workspace gate=green commit=4b96a78
2026-11-29T13:40Z C0.3 PASS contracts-typed gate=green commit=facf7ca
2026-11-29T14:01Z C0.4 PASS xtask+ci gate=green commit=c52948d
2026-11-29T15:19Z C0.5 PASS gen-ts+check-ipc+ui-skeleton gate=green commit=<pending>
2026-11-29T16:09Z C0.6 PASS settings-storage gate=green commit=<pending>
2026-11-29T16:23Z C0.7 PASS safe-path-gate gate=green commit=<pending>
2026-11-29T16:38Z C0.8 PASS runner gate=green commit=<pending>
2026-11-29T17:09Z C0.9 PASS seven-gates gate=green commit=<pending>
2026-11-29T17:30Z C0.10 PASS minimal-shell gate=green commit=<pending>
2026-12-01T06:52Z C0.11 PASS baseline-signed gate=green commit=<pending> signed=YG/2026-12-01
2026-12-01T06:58Z T-M1-01 PASS remove-weak-safepath gate=green commit=<pending> safe_path.rs=1
2026-12-01T07:08Z T-M1-02 PASS unify-error-type gate=green commit=<pending> enum-Error-outside-core=0
2026-12-01T07:16Z T-M1-03 PASS shell-and-route gate=green commit=<pending> tools=36 shell-files=3
2026-12-01T07:20Z T-M1-04 PASS command-palette gate=green commit=<pending> selftest=11/11
2026-12-01T07:16Z T-M2-01 PASS text-json gate=green commit=<pending> tests=4
2026-12-01T07:16Z T-M2-02 PASS text-xml-handwritten gate=green commit=<pending> tests=7 deps=0
2026-12-01T07:16Z T-M2-03 PASS text-codec gate=green commit=<pending> tests=8 encoding_rs=0.8
2026-12-01T07:16Z T-M2-04 PASS text-regex gate=green commit=<pending> tests=5
2026-12-01T07:16Z T-M2-05 PASS text-editor gate=green commit=<pending> tests=4
2026-12-01T07:16Z T-M2-06 PASS text-markdown gate=green commit=<pending> tests=9 deps=0
2026-12-01T07:16Z T-M3-01 PASS file-rename gate=green commit=<pending> tests=9 rollback=yes
2026-12-01T07:16Z T-M3-02 PASS file-dupes gate=green commit=<pending> tests=5 stages=3
2026-12-01T07:16Z T-M3-03 PASS destructive-confirm gate=green commit=<pending> tests=5 token=oneshot
2026-12-01T07:16Z T-M3-04 PASS file-hash gate=green commit=<pending> tests=7 vectors=3
2026-12-01T07:20Z T-M3-05 PASS file-search-rewrite gate=green commit=<pending> tests=7 depth=64 symlink=no
2026-12-01T07:20Z T-M3-06 PASS file-split-merge gate=green commit=<pending> tests=5 hash=equal
2026-12-01T07:20Z T-M3-07 PASS file-disk gate=green commit=<pending> tests=5 parallel=thread-scope
2026-12-01T07:20Z T-M3-08 PASS file-diff gate=green commit=<pending> tests=7 lcs=handwritten
2026-12-01T07:20Z T-M3-09 PASS file-fixname gate=green commit=<pending> tests=5 confirm=token
2026-12-01T07:20Z T-M3-10 PASS file-archive gate=green commit=<pending> tests=4 7z=real
2026-12-01T07:23Z T-M4-01 PASS image-convert gate=green commit=<pending> tests=7 alpha=composite-not-black dep=image-0.25.10
2026-12-01T07:26Z T-M4-02 PASS image-compress gate=green commit=<pending> tests=7 png=oxipng-9.1 jpg=quality mean_diff=reported real10=6.5pct
2026-12-01T07:28Z T-M4-03 PASS image-view gate=green commit=<pending> tests=6 header-probe=handwritten max_pixels=100MP reject-before-decode
2026-12-01T07:30Z T-M4-04 PASS image-batch gate=green commit=<pending> tests=5 idempotent=target-exists cancel=callback
2026-12-01T07:33Z T-M4-05 PASS sys-picker gate=green commit=<pending> tests=6+2 hsl=roundtrip-exact real=pillow-match
2026-12-01T07:38Z T-M4-06 PASS sys-capture gate=green commit=<pending> tests=7+3 font=5x7-bitmap annotations=rect/arrow/text/mosaic real-screencapture=4001-tcc
2026-12-01T07:43Z T-M4-07 PASS pdf-view gate=green commit=<pending> tests=6 pdf-rs=0.9 deps=pdf-0.9-cache parse-100p=3.68ms parse-5000p=55.4ms meta-limit=512 embedded-editor=false
2026-12-01T07:47Z T-M4-08 PASS sys-clipboard gate=green commit=<pending> tests=21 runner=run_with_input bin=pbcopy/pbpaste limit=settings.clipboardItems persist=clipboard-history.json restart-survives=20-items
2026-12-01T07:59Z T-M5-01 PASS bundle-external-bin gate=green commit=<pending> ffmpeg=7.1-lgpl-arm64+x86_64 7z=25.01-mac app=82.51MiB budget=120MB missing=3002 THIRD-PARTY=5-sections licenses-bundled=2
2026-12-01T08:29Z T-M5-02 PASS media-player gate=green commit=<pending> audio=afplay video=system-player controls=pause/resume/seek/volume/stop video-unsupported=3003 tests=23
