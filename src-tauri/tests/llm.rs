//! Tests de integración de utilidades de `llm` (ver tests/asr.rs).
use minutasai_lib::llm::split_chunks;

#[test]
fn split_chunks_respeta_el_maximo_y_las_lineas() {
    assert_eq!(split_chunks("a\nb\nc", 3), vec!["a\nb".to_string(), "c".to_string()]);
}

#[test]
fn split_chunks_parte_lineas_largas() {
    let chunks = split_chunks("abcdef", 4);
    assert_eq!(chunks, vec!["abcd".to_string(), "ef".to_string()]);
}
