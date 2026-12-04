//! Unit tests for Ghidra export hashing and game/export path discovery.

use super::*;

fn write_fixture_manifest(root: &Path) {
    std::fs::create_dir_all(root).unwrap();
    crate::runtime::test_support::log_config(
        root,
        &[
            ("target.executable", "arma3_x64.exe"),
            ("target.image_base", "0x140000000"),
            ("target.export_subdir", "arma3_x64"),
            ("target.sibling_hint", "a3-rust"),
        ],
    );
}

#[test]
fn export_hash_covers_tables_and_c_files_in_path_order() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("export");
    for name in EXPORT_TABLES {
        std::fs::create_dir_all(&folder).unwrap();
        std::fs::write(folder.join(name), format!("table {name}")).unwrap();
    }
    std::fs::create_dir_all(folder.join("classes")).unwrap();
    std::fs::write(folder.join("classes").join("A.c"), "int a;").unwrap();
    let first = export_sha256(&folder).unwrap();
    assert_eq!(first.len(), 64);
    // A nested deeper file is outside `*/*.c` and must not affect the hash.
    std::fs::create_dir_all(folder.join("classes").join("deep")).unwrap();
    std::fs::write(folder.join("classes").join("deep").join("B.c"), "int b;").unwrap();
    assert_eq!(export_sha256(&folder).unwrap(), first);
    std::fs::write(folder.join("classes").join("A.c"), "int changed;").unwrap();
    assert_ne!(export_sha256(&folder).unwrap(), first);
}

#[test]
fn discover_game_prefers_flag_then_known() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("a3-cpp");
    write_fixture_manifest(&root);
    std::fs::create_dir_all(root.join("data")).unwrap();
    std::fs::create_dir_all(paths::config_dir_for(&root)).unwrap();
    // Known config points at an engine folder.
    let engine = dir.path().join("engine");
    std::fs::create_dir_all(&engine).unwrap();
    std::fs::write(engine.join("arma3_x64.exe"), b"exe").unwrap();
    let export = dir.path().join("export");
    std::fs::create_dir_all(&export).unwrap();
    std::fs::write(export.join("functions.tsv"), b"").unwrap();
    std::fs::write(
        paths::config_path_for(&root),
        format!(
            "{{\n \"executable\": {},\n \"export\": {}\n}}\n",
            serde_json::to_string(&engine.join("arma3_x64.exe").to_string_lossy()).unwrap(),
            serde_json::to_string(&export.to_string_lossy()).unwrap()
        ),
    )
    .unwrap();
    let (exe, exp) = discover_game_with_env(&root, None, None, None, None).unwrap();
    assert!(exe.ends_with("arma3_x64.exe"));
    assert_eq!(Path::new(&exp), paths::resolve_path(&export).as_path());
    // Explicit flag wins even when it is wrong (Python raises for it).
    let bad = dir.path().join("missing");
    assert!(discover_game_with_env(&root, Some(&bad), None, None, None).is_err());
}

#[test]
fn discover_game_sibling_default() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("a3-cpp");
    write_fixture_manifest(&root);
    let sibling_engine = dir
        .path()
        .join("a3-rust")
        .join(".workstation")
        .join("engine");
    std::fs::create_dir_all(&sibling_engine).unwrap();
    std::fs::write(sibling_engine.join("arma3_x64.exe"), b"exe").unwrap();
    let sibling_export = dir
        .path()
        .join("a3-rust")
        .join(".workstation")
        .join("decompiled")
        .join("arma3_x64");
    std::fs::create_dir_all(&sibling_export).unwrap();
    std::fs::write(sibling_export.join("functions.tsv"), b"").unwrap();
    let (exe, _) = discover_game_with_env(&root, None, None, None, None).unwrap();
    assert!(exe.contains("a3-rust"));
}

#[test]
fn discover_game_prefers_local_reference_over_sibling() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("a3-cpp");
    write_fixture_manifest(&root);
    let sibling_engine = dir
        .path()
        .join("a3-rust")
        .join(".workstation")
        .join("engine");
    std::fs::create_dir_all(&sibling_engine).unwrap();
    std::fs::write(sibling_engine.join("arma3_x64.exe"), b"sibling-exe").unwrap();
    let sibling_export = dir
        .path()
        .join("a3-rust")
        .join(".workstation")
        .join("decompiled")
        .join("arma3_x64");
    std::fs::create_dir_all(&sibling_export).unwrap();
    std::fs::write(sibling_export.join("functions.tsv"), b"sibling").unwrap();

    let local_engine = root.join(".workstation").join("reference").join("engine");
    std::fs::create_dir_all(&local_engine).unwrap();
    std::fs::write(local_engine.join("arma3_x64.exe"), b"local-exe").unwrap();
    let local_export = root
        .join(".workstation")
        .join("reference")
        .join("decompiled")
        .join("arma3_x64");
    std::fs::create_dir_all(&local_export).unwrap();
    std::fs::write(local_export.join("functions.tsv"), b"local").unwrap();

    let (exe, exp) = discover_game_with_env(&root, None, None, None, None).unwrap();
    assert_eq!(
        Path::new(&exe),
        paths::resolve_path(&local_engine)
            .join("arma3_x64.exe")
            .as_path()
    );
    assert_eq!(
        Path::new(&exp),
        paths::resolve_path(&local_export).as_path()
    );
}

#[test]
fn discover_game_explicit_flags_ignore_corrupted_paths_json() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("a3-cpp");
    write_fixture_manifest(&root);
    std::fs::create_dir_all(paths::config_dir_for(&root)).unwrap();
    std::fs::write(paths::config_path_for(&root), "{not valid json").unwrap();

    let engine = dir.path().join("engine");
    std::fs::create_dir_all(&engine).unwrap();
    std::fs::write(engine.join("arma3_x64.exe"), b"exe").unwrap();
    let export = dir.path().join("export");
    std::fs::create_dir_all(&export).unwrap();
    std::fs::write(export.join("functions.tsv"), b"").unwrap();

    let (exe, exp) =
        discover_game_with_env(&root, Some(&engine), Some(&export), None, None).unwrap();
    assert!(exe.ends_with("arma3_x64.exe"));
    assert_eq!(Path::new(&exp), paths::resolve_path(&export).as_path());
}

#[test]
fn ensure_rebyte_layout_creates_expected_dirs_and_never_touches_bin() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("a3-cpp");
    std::fs::create_dir_all(&root).unwrap();

    ensure_rebyte_layout(&root).unwrap();

    for expected in [
        paths::rebyte_dir_for(&root),
        paths::config_dir_for(&root),
        paths::db_dir_for(&root),
        paths::tools_dir_for(&root),
        paths::logs_dir_for(&root),
        paths::run_dir_for(&root),
        paths::cache_for(&root),
        paths::trials_for(&root),
        paths::tmp_for(&root),
        paths::compile_tmp_dir_for(&root),
        paths::call_cwd_dir_for(&root),
        paths::http_tmp_dir_for(&root),
    ] {
        assert!(expected.is_dir(), "missing {}", expected.display());
    }
    assert!(
        !paths::bin_dir_for(&root).exists(),
        "setup must never create or modify .rebyte/bin/"
    );
}

#[test]
fn legacy_migration_copies_config_and_moves_toolchains_into_dot_rebyte() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("a3-cpp");
    ensure_rebyte_layout(&root).unwrap();

    let legacy_ws = paths::legacy_workstation_for(&root);
    let legacy_cfg = legacy_ws.join("rebyte").join("config");
    std::fs::create_dir_all(&legacy_cfg).unwrap();
    std::fs::write(legacy_cfg.join("peer.key"), [7u8; 32]).unwrap();
    std::fs::write(legacy_cfg.join("peer.json"), r#"{"relay":"x"}"#).unwrap();
    std::fs::create_dir_all(legacy_ws.join("msvc").join("VC")).unwrap();
    std::fs::write(legacy_ws.join("msvc").join("VC").join("marker"), b"ok").unwrap();

    migrate::migrate_legacy_config_files(&root).unwrap();
    migrate::migrate_legacy_toolchains(&root);

    assert_eq!(
        std::fs::read(paths::peer_key_path_for(&root)).unwrap(),
        [7u8; 32]
    );
    assert!(paths::peer_config_path_for(&root).is_file());
    assert!(
        paths::msvc_dir_for(&root)
            .join("VC")
            .join("marker")
            .is_file()
    );
    assert!(!legacy_ws.join("msvc").exists());
}
