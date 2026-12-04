use crate::resources::project::{ConfigKey, ProjectConfig};
use crate::resources::size_bands::*;

#[test]
fn groups_expand_to_their_phases() {
    let mut config = ProjectConfig::default();
    let band = |id: &str, min: u64, max: u64| {
        format!(
            r#"{{"id":"{id}","description":"","min_bytes":{min},"max_bytes":{max},"all_engine":true}}"#
        )
    };
    let bands = [
        band("p1", 0, 1000),
        band("sub25", 0, 25),
        band("25-50", 25, 50),
        band("50-100", 50, 100),
        band("100-150", 100, 150),
        band("150-180", 150, 180),
        band("180-215", 180, 215),
        band("215-256", 215, 256),
    ];
    for (key, text) in [
        (ConfigKey::SizeBands, format!("[{}]", bands.join(","))),
        (
            ConfigKey::SizeBandGroups,
            r#"[{"id":"p2-under50","bands":["sub25","25-50"]},
                {"id":"p2-under150","bands":["sub25","25-50","50-100","100-150"]},
                {"id":"150-256","bands":["150-180","180-215","215-256"]}]"#
                .to_string(),
        ),
    ] {
        key.apply(&mut config, &key.encode_text(&text).unwrap())
            .unwrap();
    }
    let sequence = |target: &str| config.size_band_sequence(target);
    assert_eq!(
        sequence("p2-under50"),
        ["sub25".to_string(), "25-50".to_string()]
    );
    assert_eq!(
        sequence("p2-under150"),
        ["sub25", "25-50", "50-100", "100-150"].map(str::to_string)
    );
    assert_eq!(
        sequence("150-256"),
        ["150-180", "180-215", "215-256"].map(str::to_string)
    );
    assert_eq!(sequence("p1"), ["p1".to_string()]);
    assert_eq!(sequence("sub25"), ["sub25".to_string()]);
    let p1 = config.size_band("p1").unwrap();
    assert_eq!((p1.min_bytes, p1.max_bytes), (0, 1000));
    assert!(config.size_band("nope").is_none());
}

#[test]
fn band_estimates_follow_the_size_tiers() {
    let tiny = estimate_band_usd(100, 0, 0);
    let mid = estimate_band_usd(100, 0, 100);
    let large = estimate_band_usd(100, 0, 300);
    assert!(0.0 < tiny && tiny < mid && mid < large);
    assert!((estimate_band_usd(1, 0, 0) - 0.004324).abs() < 1e-9);
    assert!(estimate_band_usd(0, 10, 0) > estimate_band_usd(0, 0, 0));
}
