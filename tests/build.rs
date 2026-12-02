//! Compiles the app's .slint files with the @nuk library.
fn main() {
    nuk_build::compile("ui/probe.slint").unwrap();
}
