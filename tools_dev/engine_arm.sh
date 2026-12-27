#!/bin/bash
# Builds the engine for 64-bit Android phones as one self-contained program. Needs: pip install ziglang
set -e
cd "$(dirname "$0")/.."
W=${W:-/tmp/mob}; mkdir -p $W/bin
for t in cc ar; do
  printf '#!/bin/bash\na=(); for x in "$@"; do case "$x" in --target=*|-target|aarch64-unknown-linux-musl) ;; *) a+=("$x");; esac; done\nexec python3 -m ziglang %s "${a[@]}"\n' "$([ $t = ar ] && echo ar || echo 'cc -target aarch64-linux-musl')" > $W/bin/z$t; chmod +x $W/bin/z$t
done
export PATH=/usr/lib/rust-1.97/bin:/root/.cargo/bin:$PATH RUSTC_BOOTSTRAP=1 CARGO_TARGET_DIR=$W/target
export CC_aarch64_unknown_linux_musl=$W/bin/zcc AR_aarch64_unknown_linux_musl=$W/bin/zar CARGO_TARGET_AARCH64_UNKNOWN_LINUX_MUSL_LINKER=$W/bin/zcc
# Newer phones use 16 KB memory pages.
RUSTFLAGS="-C link-self-contained=no -C link-arg=-Wl,-z,max-page-size=16384" cargo build --release -Zbuild-std --target aarch64-unknown-linux-musl
