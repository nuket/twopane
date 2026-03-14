# The normal instructions for using the Rust docker container are naive.
# Without mounting a cache folder, cargo will download dependency sources
# over and over and over again.

# Add a bind mount to RAM tmpfs so that cargo dependencies aren't constantly re-downloaded
# Also could place this in a permanent location like ~/Downloads
set -euo pipefail

# CARGO_CACHE=/tmp/cargo/registry
CARGO_CACHE=$HOME/Downloads/treepane/cargo/registry
mkdir -p $CARGO_CACHE

echo "Use $CARGO_CACHE"

docker run -it --rm \
    -u $(id -u):$(id -g) \
    -v $CARGO_CACHE:/usr/local/cargo/registry \
    -v $(pwd):/project -w /project rust:latest cargo build

docker run -it --rm \
    -u $(id -u):$(id -g) \
    -v $CARGO_CACHE:/usr/local/cargo/registry \
    -v $(pwd):/project -w /project rust:latest cargo build --release
