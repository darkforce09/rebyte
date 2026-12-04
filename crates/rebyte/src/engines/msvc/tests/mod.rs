//! Unit tests for MSVC argument formatting, version parsing, demangling cache, and object cache keys.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

use super::compile::object_cache::{
    ParsedSourceCache, normalize_include_target, obj_cache_key_inner, quote_rsp_arg,
};
use super::*;

#[test]
fn native_maps_unix_root_to_z_drive() {
    // `/tmp/x/y.cpp` is an absolute path only where the root is `/`.
    #[cfg(unix)]
    assert_eq!(
        native_with(Path::new("/tmp/x/y.cpp"), false),
        "Z:\\tmp\\x\\y.cpp"
    );
    assert!(native_with(Path::new("/tmp/x/y.cpp"), true).ends_with("y.cpp"));
}

#[test]
fn compile_arguments_add_cgthreads_only_under_wine() {
    let source = Path::new("/work/unit.cpp");
    let wine = compile_arguments(
        source,
        &[PathBuf::from("/work/include")],
        "/O2 /GS- /fp:fast",
        "unit.obj",
        true,
        false,
    );
    assert!(wine.contains(&"/cgthreads1".to_string()));
    assert!(wine.contains(&"/Z7".to_string()));
    assert_eq!(wine[0..2], ["/nologo".to_string(), "/c".to_string()]);
    let direct = compile_arguments(source, &[], "/O2", "unit.obj", false, false);
    assert!(!direct.contains(&"/cgthreads1".to_string()));
    assert!(direct.contains(&"/Z7".to_string()));
    let explicit = compile_arguments(source, &[], "/O2 /Zi", "unit.obj", false, false);
    assert!(!explicit.contains(&"/Z7".to_string()));
}

#[test]
fn version_parse_needs_three_parts() {
    assert_eq!(
        parse_version("Microsoft (R) C/C++ Optimizing Compiler Version 19.43.34810 for x64"),
        "19.43.34810"
    );
    assert_eq!(parse_version("Version 19.43 for x64"), "");
    assert_eq!(parse_version("nothing"), "");
}

#[test]
fn undname_output_parse() {
    let out = "Microsoft (R) Undecorator\n\nUndecoration of :- \"?foo@@YAXXZ\"\nis :- \"void __cdecl foo(void)\"\n\nUndecoration of :- \"?bar@@YAHH@Z\"\nis :- \"int __cdecl bar(int)\"\n";
    assert_eq!(
        parse_undname_output(out),
        vec![
            (
                "?foo@@YAXXZ".to_string(),
                "void __cdecl foo(void)".to_string()
            ),
            (
                "?bar@@YAHH@Z".to_string(),
                "int __cdecl bar(int)".to_string()
            ),
        ]
    );
}

#[test]
fn undname_db_round_trips_entries() {
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("rebyte.db");
    let entries = vec![
        ("?b".to_string(), "two".to_string()),
        ("?a".to_string(), "one".to_string()),
    ];
    flush_undnames_db(&db_path, &entries).unwrap();
    let mut expected = HashMap::new();
    expected.insert("?a".to_string(), "one".to_string());
    expected.insert("?b".to_string(), "two".to_string());
    assert_eq!(load_undnames_db(&db_path), expected);
}

#[test]
fn undname_flushes_from_several_threads_all_succeed() {
    let dir = tempfile::tempdir().unwrap();
    let db_path = dir.path().join("rebyte.db");
    // Pre-initialize schema once before concurrent writers race.
    let _ = rebyte_storage::Database::open_rw(&db_path).unwrap();
    std::thread::scope(|scope| {
        for tid in 0..8 {
            let db_path = &db_path;
            scope.spawn(move || {
                let entries = vec![(format!("?sym_{tid}"), format!("decl_{tid}"))];
                for _ in 0..20 {
                    flush_undnames_db(db_path, &entries).unwrap();
                }
            });
        }
    });
    let loaded = load_undnames_db(&db_path);
    assert_eq!(loaded.len(), 8);
    for tid in 0..8 {
        assert_eq!(
            loaded.get(&format!("?sym_{tid}")).map(String::as_str),
            Some(format!("decl_{tid}").as_str())
        );
    }
}

#[test]
fn obj_cache_key_tracks_transitive_includes_and_bails_on_external() {
    let dir = tempfile::tempdir().unwrap();
    let inc = dir.path().join("include");
    std::fs::create_dir_all(inc.join("engine")).unwrap();
    std::fs::create_dir_all(inc.join("area")).unwrap();
    let engine_h = inc.join("engine/engine.h");
    let class_h = inc.join("area/Foo.h");
    let src = dir.path().join("Foo.cpp");
    std::fs::write(&engine_h, "struct Base { int a; };\n").unwrap();
    std::fs::write(
        &class_h,
        "#include \"engine/engine.h\"\nstruct Foo : Base {};\n",
    )
    .unwrap();
    std::fs::write(&src, "#include \"area/Foo.h\"\nint f() { return 1; }\n").unwrap();

    let incs = std::slice::from_ref(&inc);
    let k1 = obj_cache_key_with(&src, incs, "/O2", "cl:1").unwrap();
    let k1_again = obj_cache_key_with(&src, incs, "/O2", "cl:1").unwrap();
    assert_eq!(k1, k1_again);

    // Changing flags or transitive header changes the key.
    let k_flags = obj_cache_key_with(&src, incs, "/O1", "cl:1").unwrap();
    assert_ne!(k1, k_flags);
    std::fs::write(&engine_h, "struct Base { int a; int b; };\n").unwrap();
    let k_hdr = obj_cache_key_with(&src, incs, "/O2", "cl:1").unwrap();
    assert_ne!(k1, k_hdr);

    // External / unresolvable system header bails out conservatively to None.
    let ext = dir.path().join("Ext.cpp");
    std::fs::write(&ext, "#include <stdint.h>\nint g() { return 0; }\n").unwrap();
    assert_eq!(obj_cache_key_with(&ext, incs, "/O2", "cl:1"), None);
}

#[test]
fn partition_stem_unique_batches_separates_colliding_stems() {
    let items = vec![
        (PathBuf::from("src/a/Object.cpp"), 1),
        (PathBuf::from("src/b/object.cpp"), 2),
        (PathBuf::from("src/a/Thing.cpp"), 3),
        (PathBuf::from("src/c/OBJECT.cpp"), 4),
    ];
    let batches = partition_stem_unique_batches(items, 10);
    assert_eq!(batches.len(), 3);
    for batch in &batches {
        let mut stems = HashSet::new();
        for (path, _) in batch {
            let stem = path
                .file_stem()
                .unwrap()
                .to_string_lossy()
                .to_ascii_lowercase();
            assert!(stems.insert(stem), "duplicate stem in batch: {batch:?}");
        }
    }
}

#[test]
fn quote_rsp_arg_handles_spaces_and_trailing_backslashes() {
    assert_eq!(quote_rsp_arg("/FoZ:\\plain\\dir\\"), "/FoZ:\\plain\\dir\\");
    assert_eq!(
        quote_rsp_arg("/FoZ:\\my dir\\sub\\"),
        "\"/FoZ:\\my dir\\sub\\\\\""
    );
}

#[cfg(not(windows))]
#[test]
fn neutralize_vctip_renames_idempotently_without_touching_pinned_binaries() {
    let dir = tempfile::tempdir().unwrap();
    let bin = dir
        .path()
        .join(".rebyte/tools/msvc/VC/Tools/MSVC/14.43.34808/bin/HostX64/x64");
    std::fs::create_dir_all(&bin).unwrap();
    std::fs::write(bin.join("cl.exe"), b"pinned-cl").unwrap();
    std::fs::write(bin.join("c1xx.dll"), b"pinned-c1xx").unwrap();
    std::fs::write(bin.join("c2.dll"), b"pinned-c2").unwrap();
    std::fs::write(bin.join("undname.exe"), b"pinned-undname").unwrap();
    std::fs::write(bin.join("vctip.exe"), b"telemetry").unwrap();

    assert_eq!(neutralize_vctip(dir.path()), 1);
    assert!(!bin.join("vctip.exe").exists());
    assert!(bin.join("vctip.exe.disabled").is_file());
    // Second run is a clean no-op and all pinned files remain untouched.
    assert_eq!(neutralize_vctip(dir.path()), 0);
    assert_eq!(std::fs::read(bin.join("cl.exe")).unwrap(), b"pinned-cl");
    assert_eq!(std::fs::read(bin.join("c1xx.dll")).unwrap(), b"pinned-c1xx");
    assert_eq!(std::fs::read(bin.join("c2.dll")).unwrap(), b"pinned-c2");
    assert_eq!(
        std::fs::read(bin.join("undname.exe")).unwrap(),
        b"pinned-undname"
    );
}

#[test]
fn backslash_includes_resolve_and_hash_consistently() {
    assert_eq!(normalize_include_target("sub\\foo.h"), "sub/foo.h");
    assert_eq!(normalize_include_target("sub/foo.h"), "sub/foo.h");

    let dir = tempfile::tempdir().expect("tempdir");
    let inc = dir.path().join("include");
    std::fs::create_dir_all(inc.join("sub")).expect("mkdir sub");
    let hdr = inc.join("sub/foo.h");
    let src_bs = dir.path().join("Backslash.cpp");
    let src_fs = dir.path().join("Forward.cpp");
    std::fs::write(&hdr, "struct Sub { int x; };\n").expect("write hdr");
    std::fs::write(&src_bs, "#include \"sub\\foo.h\"\nint f() { return 1; }\n").expect("write bs");
    std::fs::write(&src_fs, "#include \"sub/foo.h\"\nint f() { return 1; }\n").expect("write fs");

    let incs = std::slice::from_ref(&inc);
    let trans_bs = transitive_includes(&src_bs, incs).expect("resolve backslash include");
    let trans_fs = transitive_includes(&src_fs, incs).expect("resolve forward include");
    let canon_hdr = std::fs::canonicalize(&hdr).expect("canonicalize hdr");
    assert_eq!(trans_bs, vec![canon_hdr]);
    assert_eq!(trans_bs, trans_fs);

    let k1 = obj_cache_key_with(&src_bs, incs, "/O2", "cl:1").expect("key with backslash include");
    std::fs::write(&hdr, "struct Sub { int x; int y; };\n").expect("edit hdr");
    let k2 = obj_cache_key_with(&src_bs, incs, "/O2", "cl:1").expect("key after header edit");
    assert_ne!(
        k1, k2,
        "editing backslash-included header must invalidate key"
    );

    let ext_bs = dir.path().join("ExtBs.cpp");
    std::fs::write(&ext_bs, "#include <sys\\types.h>\nint g() { return 0; }\n").expect("write ext");
    let k_ext =
        obj_cache_key_inner(&ext_bs, incs, "/O2", "cl:1", Some("sdk:1")).expect("external key");
    assert!(!k_ext.is_empty());
}

#[test]
fn parsed_source_cache_evicts_oldest_quarter_and_overwrites_in_place() {
    let mut cache = ParsedSourceCache::new(16);
    for i in 0..16u64 {
        cache.insert_dummy_for_test(PathBuf::from(format!("/virtual/file_{i}.h")), i);
    }
    assert_eq!(cache.len(), 16);

    // Refresh entries 0..4 so they become the most recently used; entries 4..8 are now oldest.
    for i in 0..4u64 {
        assert!(cache.touch_for_test(Path::new(&format!("/virtual/file_{i}.h")), i));
    }

    // Overwriting an existing canonical path with a new size updates in place without eviction.
    cache.insert_dummy_for_test(PathBuf::from("/virtual/file_15.h"), 999);
    assert_eq!(cache.len(), 16);

    // Inserting a 17th unique path triggers ~25% eviction (4 oldest: entries 4..8).
    cache.insert_dummy_for_test(PathBuf::from("/virtual/file_16.h"), 16);
    assert_eq!(cache.len(), 13);
    for i in 0..4u64 {
        assert!(
            cache.contains(Path::new(&format!("/virtual/file_{i}.h"))),
            "recently touched entry {i} should survive eviction"
        );
    }
    for i in 4..8u64 {
        assert!(
            !cache.contains(Path::new(&format!("/virtual/file_{i}.h"))),
            "oldest entry {i} should be evicted"
        );
    }
    assert!(cache.contains(Path::new("/virtual/file_16.h")));
}

#[test]
fn demangle_at_keys_cache_by_db_path_and_single_flights_misses() {
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    let dir = tempfile::tempdir().expect("tempdir");
    let db_a = dir.path().join("a.db");
    let db_b = dir.path().join("b.db");
    flush_undnames_db(&db_a, &[("?sym@@YAXXZ".to_string(), "from_a".to_string())])
        .expect("flush db_a");
    flush_undnames_db(&db_b, &[("?sym@@YAXXZ".to_string(), "from_b".to_string())])
        .expect("flush db_b");

    let names = vec!["?sym@@YAXXZ".to_string()];
    let res_a =
        demangle_at(&names, &db_a, |_| panic!("should hit db_a cache")).expect("demangle db_a");
    assert_eq!(res_a.get("?sym@@YAXXZ").map(String::as_str), Some("from_a"));

    // Without resetting global state, a different DB path loads its own distinct cache entry.
    let res_b =
        demangle_at(&names, &db_b, |_| panic!("should hit db_b cache")).expect("demangle db_b");
    assert_eq!(res_b.get("?sym@@YAXXZ").map(String::as_str), Some("from_b"));

    // Concurrent misses on a third DB invoke `run_batch` only once and preserve negative caching.
    let db_c = dir.path().join("c.db");
    let _ = rebyte_storage::Database::open_rw(&db_c).expect("init db_c");
    let calls = Arc::new(AtomicUsize::new(0));
    let query = vec!["?fresh@@YAHXZ".to_string(), "?unknown@@YAXXZ".to_string()];
    std::thread::scope(|scope| {
        for _ in 0..6 {
            let db_c = &db_c;
            let query = &query;
            let calls = Arc::clone(&calls);
            scope.spawn(move || {
                let out = demangle_at(query, db_c, |batch| {
                    calls.fetch_add(1, Ordering::SeqCst);
                    std::thread::sleep(std::time::Duration::from_millis(20));
                    assert!(batch.contains(&"?fresh@@YAHXZ"));
                    Ok(
                        "Undecoration of :- \"?fresh@@YAHXZ\"\nis :- \"int __cdecl fresh(void)\"\n"
                            .to_string(),
                    )
                })
                .expect("demangle db_c");
                assert_eq!(
                    out.get("?fresh@@YAHXZ").map(String::as_str),
                    Some("int __cdecl fresh(void)")
                );
                assert!(!out.contains_key("?unknown@@YAXXZ"));
            });
        }
    });
    assert_eq!(calls.load(Ordering::SeqCst), 1);

    // Second lookup of the negatively cached symbol does not re-invoke `run_batch`.
    let neg_only = vec!["?unknown@@YAXXZ".to_string()];
    let out = demangle_at(&neg_only, &db_c, |_| {
        panic!("negative cache hit should not invoke run_batch")
    })
    .expect("negative cache lookup");
    assert!(out.is_empty());
}

#[test]
fn wine_shard_launcher_rewrites_prefix_in_env_and_distrobox_args_and_pch_key_tracks_changes() {
    let rebyte_dir = tempfile::tempdir().expect("tempdir");
    let base = super::wine::wine_launcher::launcher_with_rebyte_dir(
        Some(rebyte_dir.path()),
        false,
        false,
        true,
    )
    .expect("distrobox launcher");
    assert!(
        !rebyte_core::workspace::wine_default_prefix_in(rebyte_dir.path()).exists(),
        "building a Launcher must not eagerly create WINEPREFIX directories on disk"
    );
    let shard_dir = PathBuf::from("/tmp/rebyte-shard-3");
    let sharded = super::wine::wine_shards::launcher_with_wineprefix(&base, &shard_dir);
    assert_eq!(
        sharded.env.get("WINEPREFIX").map(String::as_str),
        Some("/tmp/rebyte-shard-3")
    );
    assert!(
        sharded
            .prefix
            .iter()
            .any(|arg| arg == "WINEPREFIX=/tmp/rebyte-shard-3"),
        "{:?}",
        sharded.prefix
    );

    let k1 = pch_cache_key("/O2", b"#pragma once\nint x;", "cl:14.43");
    let k2 = pch_cache_key("/O2", b"#pragma once\nint y;", "cl:14.43");
    let k3 = pch_cache_key("/O1", b"#pragma once\nint x;", "cl:14.43");
    assert_ne!(k1, k2);
    assert_ne!(k1, k3);
}

#[test]
fn obj_cache_key_bypasses_mtime_cache_for_ephemeral_trials() {
    let dir = tempfile::tempdir().expect("tempdir");
    let trial_dir = dir.path().join(".rebyte").join("trials").join("try01");
    std::fs::create_dir_all(&trial_dir).expect("mkdir");
    let src = trial_dir.join("unit.cpp");
    // Same byte length written twice rapidly within the same filesystem mtime tick.
    std::fs::write(&src, "int f() { return 1; }\n").expect("write v1");
    let k1 = obj_cache_key_with(&src, &[], "/O2", "cl:14.43").expect("key1");
    std::fs::write(&src, "int f() { return 2; }\n").expect("write v2");
    let k2 = obj_cache_key_with(&src, &[], "/O2", "cl:14.43").expect("key2");
    assert_ne!(
        k1, k2,
        "ephemeral trial file overwrites with identical length must never collide"
    );
}
