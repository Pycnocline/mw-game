#!/usr/bin/env bash
# 打安卓安装包：编译原生库，把资源打成一个归档，合成、对齐并签名。
# 用法：tools/android/build.sh 输出.apk 目标架构...（arm64-v8a 或 x86_64，后者给模拟器用）
# 需要 ANDROID_HOME 和 ANDROID_NDK_HOME，以及对应的 Rust 目标。
# 签名：设了 MW_KEYSTORE 与 MW_KEYSTORE_PASS 就用它，否则临时生成一把，
# 换了签名的安装包不能覆盖安装，要先卸载，存档会一起删掉。
set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/../.."
out="$(realpath -m "${1:?缺少输出路径}")"
shift
here=tools/android
api=28
tools="$(ls -d "$ANDROID_HOME"/build-tools/*/ | sort -V | tail -1)"
platform="$(ls -d "$ANDROID_HOME"/platforms/android-[0-9]* | sort -V | tail -1)/android.jar"
clang="$ANDROID_NDK_HOME/toolchains/llvm/prebuilt/linux-x86_64/bin"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT

for abi in "${@:?缺少目标架构}"; do
    case "$abi" in
        arm64-v8a) triple=aarch64-linux-android ;;
        x86_64) triple=x86_64-linux-android ;;
        *) echo "不支持的架构 $abi" >&2; exit 2 ;;
    esac
    under="${triple//-/_}"
    upper="${under^^}"
    export "CC_$under=$clang/$triple$api-clang" "CXX_$under=$clang/$triple$api-clang++" "AR_$under=$clang/llvm-ar"
    export "CARGO_TARGET_${upper}_LINKER=$clang/$triple$api-clang"
    # 新系统的内存页是 16 KiB，原生库要按它对齐。
    export "CARGO_TARGET_${upper}_RUSTFLAGS=-Clink-arg=-Wl,-z,max-page-size=16384"
    (cd client && cargo build --release --locked -p mw-android --target "$triple")
    mkdir -p "$work/lib/$abi"
    "$clang/llvm-strip" --strip-debug -o "$work/lib/$abi/libmw_android.so" \
        "client/target/$triple/release/libmw_android.so"
done

mkdir "$work/assets"
tar --format=gnu --sort=name --owner=0 --group=0 --mtime=@0 -cf "$work/assets/assets.tar" \
    assets/packs/default assets/packs/modern assets/fonts

"$tools/aapt2" compile --dir "$here/res" -o "$work/res.zip"
"$tools/aapt2" link -o "$work/base.apk" -I "$platform" --manifest "$here/AndroidManifest.xml" \
    -A "$work/assets" --version-code "${MW_VERSION_CODE:-1}" --version-name "${MW_BUILD:-dev}" "$work/res.zip"
# 原生库不压缩，系统才能直接从安装包里映射。
(cd "$work" && zip -q -0 -r base.apk lib)
"$tools/zipalign" -f -P 16 4 "$work/base.apk" "$work/aligned.apk"

key="${MW_KEYSTORE:-}"
export MW_KEYSTORE_PASS="${MW_KEYSTORE_PASS:-temporary}"
if [[ -z "$key" ]]; then
    key="$work/temporary.keystore"
    keytool -genkeypair -keystore "$key" -alias game -keyalg RSA -keysize 2048 -validity 10000 \
        -dname "CN=mw-game test" -storepass:env MW_KEYSTORE_PASS -keypass:env MW_KEYSTORE_PASS
fi
"$tools/apksigner" sign --ks "$key" --ks-pass env:MW_KEYSTORE_PASS --out "$out" "$work/aligned.apk"
"$tools/apksigner" verify "$out"
ls -lh "$out"
