fn main() {
    tauri_build::build();
    link_resource_into_tests();
    copy_webview2_loader();
}

/// `tauri_build` incrusta el manifest (Common Controls v6) solo en los bins
/// (`cargo:rustc-link-arg-bins`). El harness de tests de la lib (compilado
/// con `--test`) enlaza la lib completa y, en windows-gnu, la cadena wry:
/// sin manifest, al cargar `TaskDialogIndirect` de comctl32 v5.82 falla con
/// `0xC0000139`. Añadimos el MISMO archivo (bytes idénticos, sale del mismo
/// resource.rc) con `cargo:rustc-link-arg`, que aplica también a los tests.
/// El linker avisa de hojas duplicadas al fundir los bins, pero el contenido
/// es igual: la primera copia gana y el resultado es idéntico a un solo
/// recurso. En GNU solo existe `libresource.a` y se añade con `link-arg` global.
/// En MSVC, embed-resource emite `resource.lib` y lo enlaza SOLO a los bins
/// (`rustc-link-arg-bin`): el harness de tests se quedaría sin manifest y, si
/// arrastra la cadena wry (p. ej. `tauri::test::mock_app`), el .exe de tests
/// falla al arrancar con `0xC0000139` (TaskDialogIndirect de comctl32 v5).
/// `resource.lib` lo genera embed-resource durante esta misma ejecución, así
/// que solo hay que pasárselo al test con `rustc-link-arg-tests`.
fn link_resource_into_tests() {
    let Ok(out) = std::env::var("OUT_DIR") else { return };
    let archive = std::path::Path::new(&out).join("libresource.a");
    if archive.exists() {
        // Barras diagonales: el linker de windows-gnu no tolera `\` en args.
        let p = archive.to_string_lossy().replace('\\', "/");
        println!("cargo:rustc-link-arg={p}");
        return;
    }
    let msvc = std::path::Path::new(&out).join("resource.lib");
    if msvc.exists() {
        println!("cargo:rustc-link-arg-tests={}", msvc.display());
    }
}

/// El harness de `cargo test` se ejecuta desde OUT_DIR y necesita
/// WebView2Loader.dll junto al .exe (la app la recibe en target/<perfil>).
/// Si no se encuentra, solo se avisa: no rompe la compilación.
fn copy_webview2_loader() {
    let Ok(out) = std::env::var("OUT_DIR") else { return };
    let out = std::path::PathBuf::from(out);
    let dest = out.join("WebView2Loader.dll");
    if dest.exists() {
        return;
    }
    let arch = match std::env::var("CARGO_CFG_TARGET_ARCH").as_deref() {
        Ok("x86_64") => "x64",
        Ok("x86") => "x86",
        Ok("aarch64") => "arm64",
        _ => return,
    };
    // OUT_DIR = target/<perfil>/build/minutasai/<hash>/out → subir 4 = <perfil>
    let Some(profile) = out.ancestors().nth(4) else { return };
    let mut candidates = vec![profile.join("WebView2Loader.dll")];
    if let Ok(entries) = std::fs::read_dir(profile.join("build").join("webview2-com-sys")) {
        for e in entries.flatten() {
            candidates.push(e.path().join("out").join(arch).join("WebView2Loader.dll"));
        }
    }
    for src in candidates {
        if src.exists() && std::fs::copy(&src, &dest).is_ok() {
            return;
        }
    }
    println!("cargo:warning=WebView2Loader.dll no encontrada para el harness de pruebas");
}
