//! 藏起状态栏和导航栏，让游戏占满屏幕。从屏幕边缘往里划会暂时露出来。

use jni::{jni_sig, jni_str, objects::JObject, Env, JavaVM};
use winit::platform::android::activity::AndroidApp;

/// 边缘往里划时短暂显示，随后自动收起。
const SHOW_BY_SWIPE: i32 = 2;
/// 安卓 11 以前的写法：沉浸、藏导航栏、全屏，且内容铺到栏的下面。
const OLD_FLAGS: i32 = 0x1000 | 0x0200 | 0x0400 | 0x0100 | 0x0002 | 0x0004;

/// 系统栏只能在界面线程里改，所以排到那边去做。做不成只记一行，不影响游戏。
pub fn hide(app: &AndroidApp) {
    let inner = app.clone();
    app.run_on_java_main_thread(Box::new(move || {
        // SAFETY: 指针由系统给出，在进程结束前一直有效。
        let vm = unsafe { JavaVM::from_raw(inner.vm_as_ptr().cast()) };
        let done = vm.attach_current_thread(|env| {
            // SAFETY: `inner` 活着，它指向的活动对象就活着。
            let activity = unsafe { JObject::from_raw(env, inner.activity_as_ptr().cast()) };
            let window = env
                .call_method(
                    &activity,
                    jni_str!("getWindow"),
                    jni_sig!("()Landroid/view/Window;"),
                    &[],
                )?
                .l()?;
            // 先取一次根视图，窗口才算建好。
            let view = env
                .call_method(
                    &window,
                    jni_str!("getDecorView"),
                    jni_sig!("()Landroid/view/View;"),
                    &[],
                )?
                .l()?;
            if modern(env, &window).is_err() {
                env.exception_clear();
                env.call_method(
                    &view,
                    jni_str!("setSystemUiVisibility"),
                    jni_sig!("(I)V"),
                    &[OLD_FLAGS.into()],
                )?;
            }
            Ok::<_, jni::errors::Error>(())
        });
        if let Err(e) = done {
            eprintln!("系统栏没能藏起来：{e}");
        }
    }));
}

/// 安卓 11 起的写法，更早的系统没有这个方法。
fn modern(env: &mut Env, window: &JObject) -> jni::errors::Result<()> {
    let control = env
        .call_method(
            window,
            jni_str!("getInsetsController"),
            jni_sig!("()Landroid/view/WindowInsetsController;"),
            &[],
        )?
        .l()?;
    let bars = env
        .call_static_method(
            jni_str!("android/view/WindowInsets$Type"),
            jni_str!("systemBars"),
            jni_sig!("()I"),
            &[],
        )?
        .i()?;
    env.call_method(
        &control,
        jni_str!("setSystemBarsBehavior"),
        jni_sig!("(I)V"),
        &[SHOW_BY_SWIPE.into()],
    )?;
    env.call_method(&control, jni_str!("hide"), jni_sig!("(I)V"), &[bars.into()])?;
    Ok(())
}
