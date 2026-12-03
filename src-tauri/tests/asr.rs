//! Tests de integración de utilidades de `asr`.
//! Viven fuera de `src/` a propósito: el harness de tests de la lib con la
//! cadena wry enlazada necesita el manifest (ver build.rs), y los tests de
//! integración sí reciben `cargo:rustc-link-arg-tests`.
use minutasai_lib::asr::srt_time;

#[test]
fn srt_time_formatea_horas_minutos_segundos() {
    assert_eq!(srt_time(3_723_456), "01:02:03,456");
}
