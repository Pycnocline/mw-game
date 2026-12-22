#!/usr/bin/env bash
# 在已经开好的模拟器里装上安装包，看它能不能起来、切到后台再回来还活着，并截图。
# 用法：tools/android/boot_check.sh 安装包.apk 截图目录
set -euo pipefail
apk="${1:?缺少安装包}"
shots="${2:?缺少截图目录}"
app=dev.mwgame.client
mkdir -p "$shots"

alive() {
    if ! adb shell pidof "$app" > /dev/null; then
        echo "程序已经退出（$1）" >&2
        adb logcat -d -t 400 >&2
        exit 1
    fi
}
shoot() { adb exec-out screencap -p > "$shots/$1.png"; }

adb install -r "$apk"
adb logcat -c
adb shell am start -W -n "$app/android.app.NativeActivity"
# 第一次启动要解一万多个资源文件，等到界面起来为止。
for _ in $(seq 60); do
    sleep 5
    alive 启动
    if adb logcat -d | grep -q 'MSAA'; then break; fi
done
adb logcat -d | grep -q 'MSAA' || { echo "五分钟还没建好图形设备" >&2; adb logcat -d -t 400 >&2; exit 1; }
sleep 15
alive 标题界面
shoot title

adb shell input keyevent KEYCODE_HOME
sleep 5
alive 切到后台
adb shell am start -W -n "$app/android.app.NativeActivity"
sleep 10
alive 回到前台
shoot back
adb shell dumpsys meminfo "$app" | grep -E 'TOTAL|Native Heap|Graphics|EGL|GL ' || true
adb logcat -d | grep -E 'RustStdoutStderr|panicked|FATAL|libc  ' | tail -60 || true
