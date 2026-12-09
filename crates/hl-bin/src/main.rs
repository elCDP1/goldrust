//! Binario final `hl-rs`.
//!
//! H0: solo comprueba que el workspace se construye. El arranque real
//! (VFS + assets + motor) llega en hitos posteriores.

#![deny(unsafe_op_in_unsafe_fn)]

fn main() {
    eprintln!(
        "hl-rs: esqueleto H0. Todavia no hay motor ni juego que arrancar.\n\
         Consulta docs/progreso.md para el estado real del proyecto."
    );
    std::process::exit(1);
}
