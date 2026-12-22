#!/usr/bin/env bash
# 在 GitHub 的 Linux 机器上开一个没有窗口的安卓模拟器，等它启动完再返回。
# 起不来时打印模拟器自己的日志。日志在 /tmp/emulator.log。
set -euo pipefail
sdk="${ANDROID_HOME:?没有安卓开发包}"
export PATH="$sdk/cmdline-tools/latest/bin:$sdk/emulator:$sdk/platform-tools:$PATH"
# 新版命令行工具和模拟器默认找的目录不同，写死成同一个。
export ANDROID_AVD_HOME="$HOME/.android/avd"
mkdir -p "$ANDROID_AVD_HOME"
log=/tmp/emulator.log

# 让当前用户能用硬件虚拟化，否则慢到启动不完。
echo 'KERNEL=="kvm", GROUP="kvm", MODE="0666", OPTIONS+="static_node=kvm"' |
    sudo tee /etc/udev/rules.d/99-kvm.rules > /dev/null
sudo udevadm control --reload-rules
sudo udevadm trigger --name-match=kvm

image='system-images;android-34;default;x86_64'
(yes || true) 2> /dev/null | sdkmanager --install emulator platform-tools "$image" > /dev/null
echo no | avdmanager create avd -n phone -k "$image" -d pixel_6
ls -l /dev/kvm "$ANDROID_AVD_HOME"

nohup emulator -avd phone -no-window -no-audio -no-boot-anim -no-snapshot -memory 4096 -cores 4 \
    -gpu swiftshader_indirect > "$log" 2>&1 &
pid=$!
for _ in $(seq 150); do
    if [ "$(adb shell getprop sys.boot_completed 2> /dev/null | tr -d '\r')" = 1 ]; then
        echo "模拟器启动完成"
        if [ -n "${GITHUB_PATH:-}" ]; then echo "$sdk/platform-tools" >> "$GITHUB_PATH"; fi
        exit 0
    fi
    if ! kill -0 "$pid" 2> /dev/null; then
        echo "模拟器自己退出了" >&2
        cat "$log" >&2
        exit 1
    fi
    sleep 2
done
echo "五分钟还没启动完" >&2
cat "$log" >&2
exit 1
