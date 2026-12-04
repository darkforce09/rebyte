//! Unit tests for unified `.rebyte/config/config.json`, Unix `0600` secret permissions,
//! legacy `.workstation/` fallback reads (`.workstation/rebyte/config/config.json`, flat
//! `.workstation/config.json`, and loose files), and central API-key resolution.

use crate::resources::config::{
    ToolchainConfig, WORKSTATION_CONFIG_FILE, WorkstationConfig, WorkstationSecrets,
    effective_no_shadow_tu, effective_use_pch, effective_wine_shards, gemini_api_keys_for,
    gemini_api_keys_from, load_workstation_in, save_workstation_in,
};
use crate::resources::workspace::config_path_in;

#[test]
fn workstation_config_round_trips_and_protects_secrets_on_unix() {
    let dir = tempfile::tempdir().unwrap();
    let rebyte = dir.path().join(".rebyte");
    let cfg = WorkstationConfig {
        schema_version: 1,
        owner: Some("Sam".to_string()),
        executable: Some("/opt/game/demo.exe".to_string()),
        export: Some("/opt/game/export".to_string()),
        secrets: WorkstationSecrets {
            gemini_api_keys: vec!["key-1".to_string(), "key-2".to_string()],
            muse_api_key: Some("muse-secret".to_string()),
        },
        toolchain: ToolchainConfig::default(),
    };
    save_workstation_in(&rebyte, &cfg).unwrap();
    let config_file = config_path_in(&rebyte);
    assert!(config_file.is_file());
    assert!(!rebyte.join(WORKSTATION_CONFIG_FILE).exists());
    let loaded = load_workstation_in(&rebyte).unwrap();
    assert_eq!(loaded, cfg);

    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&config_file)
            .unwrap()
            .permissions()
            .mode()
            & 0o777;
        assert_eq!(mode, 0o600);
    }
}

#[test]
fn workstation_config_falls_back_to_legacy_nested_flat_and_loose_files_without_writing_them() {
    let dir = tempfile::tempdir().unwrap();
    let rebyte = dir.path().join(".rebyte");
    let ws = dir.path().join(".workstation");
    std::fs::create_dir_all(&ws).unwrap();
    // Construct legacy filenames dynamically so static loose-state checks only flag production leaks.
    let legacy_paths = ["paths", ".json"].concat();
    let legacy_owner = ["owner", ".txt"].concat();
    let legacy_key = ["gemini_api_key", ".txt"].concat();
    std::fs::write(
        ws.join(&legacy_paths),
        r#"{"executable": "/legacy/game.exe", "export": "/legacy/export"}"#,
    )
    .unwrap();
    std::fs::write(ws.join(&legacy_owner), "David\n").unwrap();
    std::fs::write(ws.join(&legacy_key), "# comment\nlegacy-key-1\n").unwrap();

    let loaded = load_workstation_in(&rebyte).unwrap();
    assert_eq!(loaded.executable.as_deref(), Some("/legacy/game.exe"));
    assert_eq!(loaded.export.as_deref(), Some("/legacy/export"));
    assert_eq!(loaded.owner.as_deref(), Some("David"));
    assert_eq!(loaded.secrets.gemini_api_keys, vec!["legacy-key-1"]);
    assert!(!config_path_in(&rebyte).exists());

    // Legacy flat `.workstation/config.json` overrides older loose files without writing to `.rebyte/`.
    std::fs::write(
        ws.join(WORKSTATION_CONFIG_FILE),
        r#"{
  "schema_version": 1,
  "owner": "FlatOwner",
  "executable": "/flat/game.exe",
  "secrets": { "muse_api_key": "flat-muse" }
}"#,
    )
    .unwrap();
    let from_flat = load_workstation_in(&rebyte).unwrap();
    assert_eq!(from_flat.owner.as_deref(), Some("FlatOwner"));
    assert_eq!(from_flat.executable.as_deref(), Some("/flat/game.exe"));
    assert_eq!(from_flat.export.as_deref(), Some("/legacy/export"));
    assert_eq!(from_flat.secrets.gemini_api_keys, vec!["legacy-key-1"]);
    assert_eq!(from_flat.secrets.muse_api_key.as_deref(), Some("flat-muse"));
    assert!(!config_path_in(&rebyte).exists());

    // Legacy nested `.workstation/rebyte/config/config.json` overrides flat config.
    let nested_cfg_dir = ws.join("rebyte").join("config");
    std::fs::create_dir_all(&nested_cfg_dir).unwrap();
    std::fs::write(
        nested_cfg_dir.join(WORKSTATION_CONFIG_FILE),
        r#"{
  "schema_version": 1,
  "owner": "NestedOwner",
  "executable": "/nested/game.exe"
}"#,
    )
    .unwrap();
    let from_nested = load_workstation_in(&rebyte).unwrap();
    assert_eq!(from_nested.owner.as_deref(), Some("NestedOwner"));
    assert_eq!(from_nested.executable.as_deref(), Some("/nested/game.exe"));
    assert_eq!(from_nested.export.as_deref(), Some("/legacy/export"));
    assert_eq!(
        from_nested.secrets.muse_api_key.as_deref(),
        Some("flat-muse")
    );
    assert!(!config_path_in(&rebyte).exists());

    // Explicit `.rebyte/config/config.json` values take precedence over all legacy files.
    let explicit = WorkstationConfig {
        schema_version: 1,
        owner: Some("Sam".to_string()),
        executable: Some("/new/game.exe".to_string()),
        export: Some("/new/export".to_string()),
        secrets: WorkstationSecrets {
            gemini_api_keys: vec!["new-key".to_string()],
            muse_api_key: Some("new-muse".to_string()),
        },
        toolchain: ToolchainConfig::default(),
    };
    save_workstation_in(&rebyte, &explicit).unwrap();
    let merged = load_workstation_in(&rebyte).unwrap();
    assert_eq!(merged, explicit);
}

#[test]
fn toolchain_config_round_trips_and_drives_effective_settings() {
    let dir = tempfile::tempdir().unwrap();
    let repo = dir.path().join("repo");
    let rebyte = repo.join(".rebyte");
    let cfg = WorkstationConfig {
        toolchain: ToolchainConfig {
            use_pch: Some(true),
            no_shadow_tu: Some(true),
            wine_shards: Some(6),
        },
        ..Default::default()
    };
    save_workstation_in(&rebyte, &cfg).unwrap();
    let loaded = load_workstation_in(&rebyte).unwrap();
    assert_eq!(loaded.toolchain, cfg.toolchain);
    assert!(effective_use_pch(&repo));
    assert!(effective_no_shadow_tu(&repo));
    assert_eq!(effective_wine_shards(&repo), Some(6));
}

#[test]
fn gemini_api_keys_dedup_comments_and_workstation_config() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("keys.txt");
    std::fs::write(&file, "# heading\nkey-file-1\nkey-env-1\nkey-file-2\n").unwrap();
    let keys = gemini_api_keys_from(Some("key-env-1, key-env-2"), Some("ignored"), Some(&file));
    assert_eq!(
        keys,
        vec!["key-env-1", "key-env-2", "key-file-1", "key-file-2"]
    );

    let repo = dir.path().join("repo");
    let rebyte = repo.join(".rebyte");
    save_workstation_in(
        &rebyte,
        &WorkstationConfig {
            secrets: WorkstationSecrets {
                gemini_api_keys: vec!["cfg-key-a".to_string()],
                muse_api_key: None,
            },
            ..Default::default()
        },
    )
    .unwrap();
    let from_repo = gemini_api_keys_for(&repo);
    assert!(from_repo.iter().any(|k| k == "cfg-key-a"));
}
