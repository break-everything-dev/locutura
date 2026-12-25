# To be read by scripts that test networks. They name a `folder`, which keeps what is fetched. This gives
# them `fetch`, and the name of the `library` that runs the networks, which it puts into the folder.
# shellcheck shell=bash

# fetch SHA256 PLACE ADDRESS
fetch() {
    if [[ ! -f "$folder/$2" ]]; then
        mkdir -p "$(dirname "$folder/$2")"
        curl --fail --silent --show-error --location --retry 5 --output "$folder/$2.part" "$3"
        echo "$1  $folder/$2.part" | sha256sum --check --quiet
        mv "$folder/$2.part" "$folder/$2"
    fi
}

# ONNX Runtime as its makers publish it for Python: a ZIP file with the library in it.
packages=https://files.pythonhosted.org/packages
if [[ "$(uname)" == Linux ]]; then
    library=libonnxruntime.so.1.32.0
    fetch 02ea12a28c069ea8510093d95a7f6ff8126bfd9fc5c0d3381c03b80fb2b424ba runtime.zip \
        "$packages/92/74/1f7c51522822e93aa91f633ebcd75688e2deebeca5901b2e6da8a8c5ad7c/onnxruntime-1.32.0-cp313-cp313-manylinux_2_28_x86_64.whl"
else
    library=onnxruntime.dll
    fetch c7f9aa98036ba2a47aa041a4a8c6d0a1f7bfe1bde44c131dcd15ce334f2f148d runtime.zip \
        "$packages/6f/ee/a776ccc71ba54de3739c20c7c815d9695c55db1d08e2b3c621452676c23f/onnxruntime-1.32.0-cp313-cp313-win_amd64.whl"
fi
if [[ ! -f "$folder/$library" ]]; then
    if command -v unzip >/dev/null; then
        unzip -q -j -d "$folder" "$folder/runtime.zip" "onnxruntime/capi/$library"
    else
        # Git for Windows has no `unzip`, but the `tar` of Windows reads ZIP files, unlike that of Git.
        "$SYSTEMROOT/System32/tar.exe" -x -f "$folder/runtime.zip" -C "$folder" --strip-components 2 \
            "onnxruntime/capi/$library"
    fi
fi
