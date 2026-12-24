#!/bin/sh
# Fetches whisper-rs-sys (with whisper.cpp inside) into target/ and adds the two functions of whisper-fit.patch.
set -eu
cd "$(dirname "$0")"
v=whisper-rs-sys-0.15.0
sum=6986c0fe081241d391f09b9a071fbcbb59720c3563628c3c829057cf69f2a56f   # as in ../Cargo.lock
mkdir -p target
rm -rf "target/$v"
curl -sSfL -A hymnbeam-research -o "target/$v.crate" https://crates.io/api/v1/crates/whisper-rs-sys/0.15.0/download
echo "$sum  target/$v.crate" | shasum -a 256 -c -
tar xzf "target/$v.crate" -C target
patch -p1 -d "target/$v" < whisper-fit.patch
