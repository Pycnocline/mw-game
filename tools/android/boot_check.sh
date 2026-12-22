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
    now=$(adb shell pidof "$app")
    if [ "${first:=$now}" != "$now" ]; then
        echo "程序中途重启过（$1）" >&2
        adb logcat -d -t 400 >&2
        exit 1
    fi
}
shoot() { adb exec-out screencap -p > "$shots/$1.png"; }

adb install -r "$apk"
# 模拟器用处理器画图，原尺寸一帧要好几秒，触摸会被当成“无响应”。
# 边长减半，密度也减半，界面排布和原尺寸一样。
adb shell wm size 540x1200
adb shell wm density 210
# 第一次全屏时系统会弹一次说明，挡住按键。
adb shell settings put secure immersive_mode_confirmations confirmed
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

# 没有存档时，回车依次是新建世界、确认创建。
adb shell input keyevent KEYCODE_ENTER
sleep 3
shoot create
adb shell input keyevent KEYCODE_ENTER
# 进世界时才会记下光影档位，没有这一行说明还停在菜单里。
for _ in $(seq 30); do
    sleep 5
    alive 进入游戏
    if adb logcat -d | grep -q '着色器：'; then break; fi
done
adb logcat -d | grep -q '着色器：' || { echo "没有进到世界里" >&2; adb logcat -d -t 400 >&2; exit 1; }
sleep 45
alive 进入游戏
shoot world

# 左下摇杆往前推两秒，右半边拖动转视角，再按住挖一会儿。
size=$(adb shell wm size | grep -oE '[0-9]+x[0-9]+' | tail -1)
short=$(echo "$size" | tr x '\n' | sort -n | head -1)
long=$(echo "$size" | tr x '\n' | sort -n | tail -1)
adb shell input swipe $((long / 8)) $((short * 4 / 5)) $((long / 8)) $((short / 2)) 2000
adb shell input swipe $((long * 5 / 8)) $((short / 2)) $((long * 5 / 8)) $((short * 4 / 5)) 600
sleep 8
shoot walked
adb shell input swipe $((long / 2)) $((short / 2)) $((long / 2)) $((short / 2)) 2500
sleep 8
shoot dug

# 返回键打开暂停菜单；切后台再回来，世界还在。
adb shell input keyevent KEYCODE_BACK
sleep 8
alive 暂停
shoot pause
adb shell input keyevent KEYCODE_HOME
sleep 5
adb shell am start -W -n "$app/android.app.NativeActivity"
sleep 10
alive 游戏中切后台再回来
shoot resumed
adb shell dumpsys meminfo "$app" | grep -E 'TOTAL|Native Heap|Graphics|EGL|GL ' || true
adb logcat -d | grep -E 'RustStdoutStderr|panicked|FATAL|libc  ' | tail -60 || true
