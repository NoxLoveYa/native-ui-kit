//! Compiles the app's .slint files with the @nuk library.
fn main() {
    // Check P4 finds elements by accessible label through the testing backend's ElementHandle API, which needs the
    // compiler's debug info. The Slint compiler reads this variable when its configuration is created.
    // SAFETY: a build script is single-threaded at this point, so nothing reads the environment concurrently.
    unsafe { std::env::set_var("SLINT_EMIT_DEBUG_INFO", "1") };
    nuk_build::compile("ui/probe.slint").unwrap();
}
