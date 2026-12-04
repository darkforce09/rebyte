use std::path::Path;

use sha2::{Digest as _, Sha256};

use crate::resources::workspace::*;

#[test]
fn verbatim_windows_paths_have_a_plain_form() {
    assert_eq!(
        plain_form(r"\\?\J:\a3-cpp\engine\include").as_deref(),
        Some(r"J:\a3-cpp\engine\include")
    );
    assert_eq!(
        plain_form(r"\\?\UNC\host\share\a3-cpp").as_deref(),
        Some(r"\\host\share\a3-cpp")
    );
    assert_eq!(plain_form(r"\\?\Volume{0b1c}\a3-cpp"), None);
    assert_eq!(plain_form(r"J:\a3-cpp\engine\include"), None);
    assert_eq!(plain_form("/home/sam/a3-cpp/engine/include"), None);
}

#[test]
fn resolved_path_is_never_in_verbatim_form() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("Thing.cpp");
    std::fs::write(&file, "int f();\n").unwrap();
    let resolved = resolve_path(&file);
    assert!(resolved.is_absolute());
    assert!(
        !resolved.to_string_lossy().starts_with(r"\\?\"),
        "{}",
        resolved.display()
    );
    assert_eq!(std::fs::read_to_string(&resolved).unwrap(), "int f();\n");
}

#[test]
fn read_text_gives_unix_line_endings() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("Thing.cpp");
    std::fs::write(&file, "int f() {\r\n  return 1;\r\n}\r\n").unwrap();
    assert_eq!(read_text(&file).unwrap(), "int f() {\n  return 1;\n}\n");
    std::fs::write(&file, "a\rb\n").unwrap();
    assert_eq!(read_text(&file).unwrap(), "a\nb\n");
    assert!(read_text(&dir.path().join("missing.cpp")).is_err());
}

#[test]
fn linked_worktree_shares_main_workstation() {
    let dir = tempfile::tempdir().unwrap();
    let main = dir.path().join("repo");
    let linked = dir.path().join("repo").join(".worktrees").join("area");
    std::fs::create_dir_all(main.join(".git").join("worktrees").join("area")).unwrap();
    std::fs::create_dir_all(&linked).unwrap();
    // Query before `.git` exists to confirm uninitialized temp dirs do not poison the cache.
    assert_eq!(main_checkout(&linked), linked);
    assert_eq!(worktree_name_for(&linked), "main");

    let gitdir = main.join(".git").join("worktrees").join("area");
    std::fs::write(
        linked.join(".git"),
        format!("gitdir: {}\n", gitdir.display()),
    )
    .unwrap();
    assert_eq!(main_checkout(&linked), main);
    assert_eq!(rebyte_dir_for(&linked), main.join(".rebyte"));
    assert_eq!(legacy_workstation_for(&linked), main.join(".workstation"));
    assert_eq!(worktree_name_for(&linked), "area");
    // Repeated lookups hit the checkout cache consistently.
    assert_eq!(main_checkout(&linked), main);
    assert_eq!(worktree_name_for(&linked), "area");
}

#[test]
fn plain_checkout_uses_own_workstation() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("repo");
    std::fs::create_dir_all(root.join(".git")).unwrap();
    assert_eq!(main_checkout(&root), root);
    assert_eq!(worktree_name_for(&root), "main");
}

#[test]
fn workspace_caches_plain_and_linked_worktree_paths() {
    let dir = tempfile::tempdir().unwrap();
    let main = dir.path().join("repo");
    let linked = main.join(".worktrees").join("wave-b");
    let gitdir = main.join(".git").join("worktrees").join("wave-b");
    std::fs::create_dir_all(&gitdir).unwrap();
    std::fs::create_dir_all(&linked).unwrap();
    std::fs::create_dir_all(main.join(".rebyte")).unwrap();
    crate::resources::config::save_workstation_in(
        &main.join(".rebyte"),
        &crate::resources::config::WorkstationConfig {
            owner: Some("David".to_string()),
            ..Default::default()
        },
    )
    .unwrap();
    std::fs::write(
        linked.join(".git"),
        format!("gitdir: {}\n", gitdir.display()),
    )
    .unwrap();

    let ws_main = Workspace::for_root(&main);
    let main_canon = resolve_path(&main);
    assert_eq!(ws_main.root(), main_canon.as_path());
    assert_eq!(ws_main.main_checkout(), main_canon.as_path());
    assert_eq!(ws_main.worktree(), "main");
    assert_eq!(ws_main.rebyte_dir(), main_canon.join(".rebyte").as_path());
    assert_eq!(
        ws_main.engine_src(),
        main_canon.join("engine/src").as_path()
    );
    assert_eq!(
        ws_main.engine_include(),
        main_canon.join("engine/include").as_path()
    );

    let ws_linked_orig = Workspace::for_root(&linked);
    let ws_linked = ws_linked_orig.clone();
    assert_eq!(ws_linked_orig.root(), ws_linked.root());
    let linked_canon = resolve_path(&linked);
    assert_eq!(ws_linked.root(), linked_canon.as_path());
    assert_eq!(ws_linked.main_checkout(), main_canon.as_path());
    assert_eq!(ws_linked.worktree(), "wave-b");
    assert_eq!(ws_linked.rebyte_dir(), main_canon.join(".rebyte").as_path());
    assert_eq!(
        ws_linked.engine_src(),
        linked_canon.join("engine/src").as_path()
    );

    let env_owner = crate::resources::config::env().owner;
    let expected_owner = env_owner.as_deref().unwrap_or("David");
    assert_eq!(ws_main.owner(), expected_owner);
    assert_eq!(ws_linked.owner(), expected_owner);
    assert_eq!(owner_for(&linked), expected_owner);
}

#[test]
fn find_root_walks_up_to_marker_and_resolves_engine_paths() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("checkout");
    let nested = root.join("crates").join("foundation");
    std::fs::create_dir_all(&nested).unwrap();
    std::fs::write(root.join(ROOT_MARKER), "marker\n").unwrap();

    assert_eq!(find_root(&nested), Some(root.clone()));
    assert_eq!(
        resolve_engine_path(&root, "src/uav/Uav.cpp"),
        root.join("engine").join("src/uav/Uav.cpp")
    );
    assert_eq!(
        resolve_engine_path(&root, "engine/src/uav/Uav.cpp"),
        root.join("engine/src/uav/Uav.cpp")
    );
}

#[test]
fn pins_are_read_from_the_log() {
    use rebyte_storage::{Database, OpBody, PeerKey};
    let dir = tempfile::tempdir().unwrap();
    assert!(pins_for(dir.path()).is_err());
    let db = Database::open_rw(&rebyte_db_path_for(dir.path())).unwrap();
    let key = PeerKey::load_or_create(&peer_key_path_for(dir.path())).unwrap();
    let log = db.oplog();
    log.append(&key, 1, OpBody::PeerGenesis { name: "Sam".into() })
        .unwrap();
    for (at, (name, digest)) in [("cl.exe", "abc123"), ("export", "def456")]
        .into_iter()
        .enumerate()
    {
        log.append(
            &key,
            2 + at as u64,
            OpBody::PinSet {
                name: name.into(),
                digest: digest.into(),
            },
        )
        .unwrap();
    }
    drop(db);
    let pins = pins_for(dir.path()).unwrap();
    assert_eq!(pins.get("cl.exe").map(String::as_str), Some("abc123"));
    assert_eq!(pins.get("export").map(String::as_str), Some("def456"));
    assert_eq!(pins.len(), 2);
}

#[test]
fn hex_bytes_and_sha256_file_match_known_and_multichunk_inputs() {
    assert_eq!(hex_bytes(&[]), "");
    assert_eq!(hex_bytes(&[0x00, 0x0a, 0x5f, 0xff]), "000a5fff");

    let dir = tempfile::tempdir().unwrap();
    let small = dir.path().join("blob");
    std::fs::write(&small, b"hello").unwrap();
    assert_eq!(
        sha256_file(&small).unwrap(),
        "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824"
    );

    // Exceed the 64 KiB streaming buffer to exercise multi-chunk hashing.
    let large_bytes = vec![0x5au8; 150_000];
    let large = dir.path().join("large.bin");
    std::fs::write(&large, &large_bytes).unwrap();
    let expected = hex_bytes(&Sha256::digest(&large_bytes));
    assert_eq!(sha256_file(&large).unwrap(), expected);
}

#[test]
fn owner_env_wins_over_file() {
    let dir = tempfile::tempdir().unwrap();
    assert_eq!(owner_in(dir.path(), None), "");
    crate::resources::config::save_workstation_in(
        dir.path(),
        &crate::resources::config::WorkstationConfig {
            owner: Some("David".to_string()),
            ..Default::default()
        },
    )
    .unwrap();
    assert_eq!(owner_in(dir.path(), Some(" Sam ")), "Sam");
    assert_eq!(owner_in(dir.path(), None), "David");
    assert_eq!(owner_in(dir.path(), Some("")), "David");
    assert_eq!(owner_in(dir.path(), Some("   ")), "David");
    assert_eq!(
        owner_in(Path::new("/nonexistent/workstation/path"), Some("  Sam  ")),
        "Sam"
    );
}

#[test]
fn strict_law4_worktree_resolution_enforces_dot_worktrees() {
    let dir = tempfile::tempdir().unwrap();
    let main = dir.path().join("repo");
    let wt = main.join(".worktrees").join("wave-a");
    let outside = dir.path().join("outside-wt");
    std::fs::create_dir_all(&wt).unwrap();
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(main.join(ROOT_MARKER), "root\n").unwrap();
    std::fs::write(wt.join(ROOT_MARKER), "wt\n").unwrap();
    std::fs::write(outside.join(ROOT_MARKER), "outside\n").unwrap();

    assert_eq!(
        resolve_worktree_checkout(&main, "main").unwrap(),
        resolve_path(&main)
    );
    assert_eq!(
        resolve_worktree_checkout(&main, "wave-a").unwrap(),
        resolve_path(&wt)
    );
    // Reject path traversal, absolute paths, and worktrees outside `.worktrees/`.
    assert!(!is_valid_worktree_segment(".."));
    assert!(!is_valid_worktree_segment("../outside-wt"));
    assert!(!is_valid_worktree_segment("/tmp/foo"));
    assert!(resolve_worktree_checkout(&main, "../outside-wt").is_err());
    assert!(resolve_worktree_checkout(&main, "outside-wt").is_err());
    assert!(resolve_worktree_checkout(&main, "missing-wt").is_err());
}

#[test]
fn rebyte_machine_paths_centralize_subfolders_and_check_unix_sun_len() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("repo");
    std::fs::create_dir_all(root.join(".git")).unwrap();

    let ws = root.join(".workstation");
    let rebyte = root.join(".rebyte");
    assert_eq!(legacy_workstation_for(&root), ws);
    assert_eq!(rebyte_dir_for(&root), rebyte);
    assert_eq!(bin_dir_for(&root), rebyte.join("bin"));
    assert_eq!(config_dir_for(&root), rebyte.join("config"));
    assert_eq!(
        config_path_for(&root),
        rebyte.join("config").join("config.json")
    );
    assert_eq!(db_dir_for(&root), rebyte.join("db"));
    assert_eq!(
        rebyte_db_path_for(&root),
        rebyte.join("db").join("state.db")
    );
    assert_eq!(
        export_db_path_for(&root),
        rebyte.join("db").join("analysis.db")
    );
    assert_eq!(
        telemetry_db_path_for(&root),
        rebyte.join("db").join("telemetry.db")
    );
    assert_eq!(cache_db_path_for(&root), rebyte.join("db").join("cache.db"));
    assert_eq!(tools_dir_for(&root), rebyte.join("tools"));
    assert_eq!(msvc_dir_for(&root), rebyte.join("tools").join("msvc"));
    assert_eq!(
        msvc_wine_dir_for(&root),
        rebyte.join("tools").join("msvc-wine")
    );
    assert_eq!(
        wine_default_prefix_for(&root),
        rebyte.join("tools").join("wine").join("default")
    );
    assert_eq!(
        wine_shards_dir_for(&root),
        rebyte.join("tools").join("wine").join("shards")
    );
    assert_eq!(ghidra_dir_for(&root), rebyte.join("tools").join("ghidra"));
    assert_eq!(jdk_dir_for(&root), rebyte.join("tools").join("jdk"));
    assert_eq!(logs_dir_for(&root), rebyte.join("logs"));
    assert_eq!(run_dir_for(&root), rebyte.join("run"));
    assert_eq!(trials_for(&root), rebyte.join("trials"));
    assert_eq!(cache_for(&root), rebyte.join("cache"));
    assert_eq!(obj_cache_dir_for(&root), rebyte.join("cache").join("objs"));
    assert_eq!(pch_cache_dir_for(&root), rebyte.join("cache").join("pch"));
    assert_eq!(
        msvc_download_cache_dir_for(&root),
        rebyte.join("cache").join("msvc-download")
    );
    assert_eq!(tmp_for(&root), rebyte.join("tmp"));
    assert_eq!(
        compile_tmp_dir_for(&root),
        rebyte.join("tmp").join("compile")
    );
    assert_eq!(call_cwd_dir_for(&root), rebyte.join("tmp").join("call-cwd"));
    assert_eq!(http_tmp_dir_for(&root), rebyte.join("tmp").join("http"));

    assert_eq!(
        crate::daemon_ipc::daemon_files::app_sock_path_for(&root),
        rebyte.join("run").join("daemon.sock")
    );
    assert_eq!(
        crate::daemon_ipc::daemon_files::app_lock_path_for(&root),
        rebyte.join("run").join("daemon.lock")
    );
    assert_eq!(
        crate::daemon_ipc::daemon_files::app_start_lock_path_for(&root),
        rebyte.join("run").join("daemon.start.lock")
    );
    assert_eq!(
        crate::daemon_ipc::daemon_files::app_log_path_for(&root),
        rebyte.join("logs").join("daemon.log")
    );

    #[cfg(unix)]
    {
        let too_long = dir
            .path()
            .join("a".repeat(crate::daemon_ipc::daemon_files::MAX_UNIX_SOCK_PATH_BYTES));
        let ep = crate::daemon_ipc::transport::IpcEndpoint::for_main_checkout(&too_long);
        let err = match crate::daemon_ipc::transport::IpcListener::bind(&ep) {
            Ok(_) => panic!("over-long Unix socket path must fail with clear SUN_LEN error"),
            Err(err) => err,
        };
        assert!(err.to_string().contains("SUN_LEN"), "{err}");
    }
}

#[test]
fn a_long_stem_gets_a_short_trial_folder() {
    assert_eq!(trial_stem_folder("UavPilot"), "UavPilot");
    let at_limit = "a".repeat(40);
    assert_eq!(trial_stem_folder(&at_limit), at_limit);

    let mut long = String::from("InvokerLambda__public__void___cdecl_");
    while long.len() < 129 {
        long.push('x');
    }
    let folder = trial_stem_folder(&long);
    assert_eq!(folder.len(), 21);
    assert!(folder.starts_with("InvokerLambd-"), "{folder}");
    assert_eq!(folder, trial_stem_folder(&long));
    let sibling = format!("{}y", &long[..128]);
    assert_ne!(folder, trial_stem_folder(&sibling));

    // The longest file of a try folder stays inside what the MSVC compiler opens on Windows.
    let work = Path::new(r"J:\a3-cpp\.rebyte\trials\_wt\large-trial");
    let header = unit_trials_in(work, "cpp-runtime", &long)
        .join("140e41760")
        .join("l3")
        .join("try01")
        .join("include")
        .join("cpp-runtime")
        .join(format!("{long}.h"));
    assert!(header.to_string_lossy().len() < 260, "{}", header.display());
    assert_eq!(
        unit_trials_in(work, "uav", "UavPilot"),
        work.join("uav").join("UavPilot")
    );
}
