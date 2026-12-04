//! The typed keys of the project configuration. Each key is one field of [`ProjectConfig`],
//! stored in the operation log as a `config.set` whose value is the field encoded with `postcard`.

use serde::Serialize;
use serde::de::DeserializeOwned;

use super::schema::{LayerSpec, LibrarySpec, ProjectConfig, SizeBand, SizeBandGroup};
use crate::Error;
use crate::number_text::parse_hex;

/// A value type a configuration key can hold, with its command-line text form.
trait ConfigValue: Serialize + DeserializeOwned + Sized {
    fn from_text(text: &str) -> Result<Self, Error>;
    fn to_text(&self) -> String;
}

impl ConfigValue for String {
    fn from_text(text: &str) -> Result<Self, Error> {
        Ok(text.to_string())
    }
    fn to_text(&self) -> String {
        self.clone()
    }
}

impl ConfigValue for Option<String> {
    fn from_text(text: &str) -> Result<Self, Error> {
        Ok((!text.is_empty()).then(|| text.to_string()))
    }
    fn to_text(&self) -> String {
        self.clone().unwrap_or_default()
    }
}

impl ConfigValue for u64 {
    fn from_text(text: &str) -> Result<Self, Error> {
        parse_hex(text).ok_or_else(|| Error::Message(format!("`{text}` is not a hex address")))
    }
    fn to_text(&self) -> String {
        format!("{self:#x}")
    }
}

impl ConfigValue for Option<u64> {
    fn from_text(text: &str) -> Result<Self, Error> {
        if text.trim().is_empty() {
            Ok(None)
        } else {
            u64::from_text(text).map(Some)
        }
    }
    fn to_text(&self) -> String {
        self.map(|v| v.to_text()).unwrap_or_default()
    }
}

/// Lists are typed on the command line as JSON arrays.
macro_rules! json_list_value {
    ($($ty:ty),*) => {$(
        impl ConfigValue for Vec<$ty> {
            fn from_text(text: &str) -> Result<Self, Error> {
                serde_json::from_str(text)
                    .map_err(|e| Error::Message(format!("expected a JSON array: {e}")))
            }
            fn to_text(&self) -> String {
                serde_json::to_string_pretty(self).unwrap_or_default()
            }
        }
    )*};
}

json_list_value!(String, LayerSpec, LibrarySpec, SizeBand, SizeBandGroup);

fn encode<T: Serialize>(value: &T) -> Result<Vec<u8>, Error> {
    postcard::to_stdvec(value).map_err(|e| Error::Message(format!("encoding config value: {e}")))
}

fn decode<T: DeserializeOwned>(name: &str, bytes: &[u8]) -> Result<T, Error> {
    postcard::from_bytes(bytes)
        .map_err(|e| Error::Message(format!("decoding config value `{name}`: {e}")))
}

macro_rules! config_keys {
    ($($variant:ident => $name:literal, $section:ident . $field:ident : $ty:ty;)*) => {
        /// One field of the project configuration.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        pub enum ConfigKey {
            $($variant,)*
        }

        impl ConfigKey {
            /// Every key, in display order.
            pub const ALL: &'static [ConfigKey] = &[$(ConfigKey::$variant,)*];

            /// Dotted key name, e.g. `target.image_base`.
            pub fn name(self) -> &'static str {
                match self {
                    $(ConfigKey::$variant => $name,)*
                }
            }

            /// The field's value in `config`, encoded for a `config.set` operation.
            pub fn encode(self, config: &ProjectConfig) -> Result<Vec<u8>, Error> {
                match self {
                    $(ConfigKey::$variant => encode(&config.$section.$field),)*
                }
            }

            /// Sets the field in `config` from a `config.set` value.
            pub fn apply(self, config: &mut ProjectConfig, bytes: &[u8]) -> Result<(), Error> {
                match self {
                    $(ConfigKey::$variant => {
                        config.$section.$field = decode::<$ty>($name, bytes)?;
                    })*
                }
                Ok(())
            }

            /// Encodes the command-line text form of a value for this key.
            pub fn encode_text(self, text: &str) -> Result<Vec<u8>, Error> {
                match self {
                    $(ConfigKey::$variant => encode(&<$ty as ConfigValue>::from_text(text)?),)*
                }
            }

            /// The field's value in `config` as command-line text.
            pub fn show(self, config: &ProjectConfig) -> String {
                match self {
                    $(ConfigKey::$variant => ConfigValue::to_text(&config.$section.$field),)*
                }
            }
        }
    };
}

config_keys! {
    ProjectName => "project.name", project.name: String;
    ProjectDisplayTitle => "project.display_title", project.display_title: String;
    TargetExecutable => "target.executable", target.executable: String;
    TargetImageBase => "target.image_base", target.image_base: u64;
    TargetMemAllocPtr => "target.mem_alloc_ptr", target.mem_alloc_ptr: Option<u64>;
    TargetExportSubdir => "target.export_subdir", target.export_subdir: String;
    TargetSiblingHint => "target.sibling_hint", target.sibling_hint: Option<String>;
    CompilerToolset => "compiler.toolset", compiler.toolset: String;
    CompilerFlags => "compiler.flags", compiler.flags: String;
    AreasDeferred => "areas.deferred", areas.deferred: Vec<String>;
    AreasLayers => "areas.layers", areas.layers: Vec<LayerSpec>;
    AreasLibraries => "areas.libraries", areas.libraries: Vec<LibrarySpec>;
    SizeBands => "size_bands.bands", size_bands.bands: Vec<SizeBand>;
    SizeBandGroups => "size_bands.groups", size_bands.groups: Vec<SizeBandGroup>;
    ReportSubtitle => "report.subtitle", report.subtitle: String;
    ReportLibrariesFootnote => "report.libraries_footnote", report.libraries_footnote: String;
}

impl ConfigKey {
    /// The key named `name`.
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.iter().copied().find(|key| key.name() == name)
    }

    /// Builds a configuration from stored `(key, value)` pairs on top of the defaults. Keys this
    /// build does not know are skipped.
    pub fn build(pairs: &[(String, Vec<u8>)]) -> Result<ProjectConfig, Error> {
        let mut config = ProjectConfig::default();
        for (name, value) in pairs {
            if let Some(key) = Self::parse(name) {
                key.apply(&mut config, value)?;
            }
        }
        Ok(config)
    }
}

#[cfg(test)]
mod tests {
    use super::{ConfigKey, ProjectConfig};

    #[test]
    fn every_key_round_trips_through_its_encoding_and_text() {
        let mut config = ProjectConfig::default();
        let set = |config: &mut ProjectConfig, name: &str, text: &str| {
            let key = ConfigKey::parse(name).unwrap();
            let bytes = key.encode_text(text).unwrap();
            key.apply(config, &bytes).unwrap();
        };
        set(&mut config, "target.image_base", "0x140000000");
        set(&mut config, "target.mem_alloc_ptr", "0x1420c20c8");
        set(
            &mut config,
            "areas.layers",
            r#"[{"id":"base","areas":["shared"]}]"#,
        );
        set(
            &mut config,
            "size_bands.bands",
            r#"[{"id":"b","all_engine":true,"min_bytes":0,"max_bytes":25,"description":"tiny"}]"#,
        );
        assert_eq!(config.target.image_base, 0x1_4000_0000);
        assert_eq!(config.target.mem_alloc_ptr, Some(0x1_420c_20c8));
        let pairs: Vec<(String, Vec<u8>)> = ConfigKey::ALL
            .iter()
            .map(|key| (key.name().to_string(), key.encode(&config).unwrap()))
            .collect();
        assert_eq!(ConfigKey::build(&pairs).unwrap(), config);
        assert_eq!(ConfigKey::TargetImageBase.show(&config), "0x140000000");
        assert!(ConfigKey::parse("schema_version").is_none());
    }
}
