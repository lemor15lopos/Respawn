#![cfg(target_os = "android")]

pub use respawn::android::{Java_app_respawn_chat_Puente_empezar, Java_app_respawn_chat_Puente_recibir};

#[unsafe(no_mangle)]
fn android_main(app: slint::android::AndroidApp) {
    respawn::android::principal(app);
}
