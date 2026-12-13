//! The fixture library in the daemon (VS2-11): the bundled QLC+ set plus user profiles,
//! `specs/modules/fixture-library.md` LIB-12..14. The only part of the library with I/O.
//!
//! Loading reads only the headers of the `.qxf` files; a file is converted when it is picked.
//! Nothing here is on the tick thread: the daemon loads the library on its own thread and
//! answers library requests in the client threads (`ipc`), so output never waits for it.

use std::fs;
use std::path::{Path, PathBuf};

use cmdmx_core::library::channel_list::{self, ChannelList};
use cmdmx_core::library::gdtf;
use cmdmx_core::library::qlcplus::{self, Import, ImportReport};
use cmdmx_core::library::{Entry, EntryMode, Index, Manufacturer};
use cmdmx_core::profile::Profile;

/// Most results a search returns (LIB-14).
const SEARCH_LIMIT: usize = 50;
/// LIB-21: models listed without a manufacturer.
const MODELS_LIMIT: usize = 500;

/// LIB-40: a plain dimmer that is always there, like a QLC+ entry.
const GENERIC_DIMMER: &str = r#"{
  "manufacturer": "Generic", "model": "Dimmer", "source": "builtin",
  "modes": [
    {"name": "1 channel", "footprint": 1,
     "attributes": [{"name": "Dimmer", "group": "I", "kind": "Htp", "channel": 1, "default": 0.0}]},
    {"name": "2 channel 16-bit", "footprint": 2,
     "attributes": [{"name": "Dimmer", "group": "I", "kind": "Htp", "channel": 1, "fine_channel": 2, "default": 0.0}]}
  ]
}"#;

pub struct Library {
    index: Index,
    /// Bundled QLC+ folder; the paths below it name the source of a converted profile.
    qlcplus_dir: Option<PathBuf>,
    user_dir: PathBuf,
}

/// LIB-33/34: read a `.gdtf` file (at most 100 MB) and convert it. Takes no library lock; a
/// parser panic becomes an error. The error always names the file.
pub fn read_gdtf(path: &str) -> Result<(Import, Vec<u8>), String> {
    const MAX: u64 = 100 * 1024 * 1024;
    let name = Path::new(path)
        .file_name()
        .map_or_else(|| path.to_string(), |n| n.to_string_lossy().into_owned());
    let size = fs::metadata(path)
        .map_err(|e| format!("{name}: {e}"))?
        .len();
    if size > MAX {
        return Err(format!("{name}: the file is over 100 MB"));
    }
    let bytes = fs::read(path).map_err(|e| format!("{name}: {e}"))?;
    convert_gdtf(&name, bytes)
}

/// LNK-11: convert the bytes of a `.gdtf` file; `name` is the file's name, for the errors and the
/// profile's source.
pub fn convert_gdtf(name: &str, bytes: Vec<u8>) -> Result<(Import, Vec<u8>), String> {
    let source = format!("gdtf:{name}");
    let import = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        gdtf::import(&bytes, &source)
    }))
    .map_err(|_| format!("{name}: the GDTF importer failed on this file"))?
    .map_err(|e| format!("{name}: {e}"))?;
    Ok((import, bytes))
}

impl Library {
    /// True when the index holds a user profile for this fixture (an import replaces it).
    pub fn has_user_profile(&self, manufacturer: &str, model: &str) -> bool {
        self.entry(manufacturer, model)
            .is_ok_and(|e| e.source == "user")
    }

    /// Index the bundled `*.qxf` files (recursively) and the user's `*.json` profiles. Problems
    /// are warnings, one per file or folder; a missing user folder is fine and is not created.
    pub fn load(qlcplus_dir: Option<&Path>, user_dir: &Path) -> (Library, Vec<String>) {
        let mut lib = Library {
            index: Index::default(),
            qlcplus_dir: qlcplus_dir.map(Path::to_path_buf),
            user_dir: user_dir.to_path_buf(),
        };
        let mut warnings = Vec::new();
        if let Some(dir) = qlcplus_dir {
            lib.index_qlcplus(dir, &mut warnings);
        }
        // After the QLC+ folder, before the user folder: a later non-user entry replaces an
        // earlier one, and a user entry is never replaced.
        match Profile::from_json(GENERIC_DIMMER) {
            Ok(p) => {
                let modes = p.modes.iter().map(entry_mode).collect();
                lib.add(
                    p.manufacturer,
                    p.model,
                    modes,
                    "builtin",
                    Path::new(""),
                    &mut warnings,
                );
            }
            Err(e) => warnings.push(format!("built-in Generic Dimmer: {e}")),
        }
        match fs::read_dir(user_dir) {
            Ok(files) => {
                for path in files.flatten().map(|f| f.path()) {
                    if path.extension().is_some_and(|x| x == "json") {
                        lib.index_user(&path, &mut warnings);
                    }
                }
            }
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => warnings.push(format!("{}: {e}", user_dir.display())),
        }
        (lib, warnings)
    }

    fn index_qlcplus(&mut self, dir: &Path, warnings: &mut Vec<String>) {
        let files = match fs::read_dir(dir) {
            Ok(f) => f,
            Err(e) => return warnings.push(format!("{}: {e}", dir.display())),
        };
        for file in files.flatten() {
            let path = file.path();
            // `file_type` does not follow symlinks, so a link loop cannot trap the walk.
            if file.file_type().is_ok_and(|t| t.is_dir()) {
                self.index_qlcplus(&path, warnings);
            } else if path.extension().is_some_and(|x| x == "qxf") {
                let header = fs::read_to_string(&path)
                    .map_err(|e| e.to_string())
                    .and_then(|xml| qlcplus::header(&xml).map_err(|e| e.to_string()));
                match header {
                    Ok(h) => self.add(h.manufacturer, h.model, h.modes, "qlcplus", &path, warnings),
                    Err(e) => warnings.push(format!("{}: {e}", path.display())),
                }
            }
        }
    }

    fn index_user(&mut self, path: &Path, warnings: &mut Vec<String>) {
        let profile = fs::read_to_string(path)
            .map_err(|e| e.to_string())
            .and_then(|json| Profile::from_json(&json).map_err(|e| e.to_string()));
        match profile {
            Ok(p) => {
                let modes = p.modes.iter().map(entry_mode).collect();
                self.add(p.manufacturer, p.model, modes, "user", path, warnings);
            }
            Err(e) => warnings.push(format!("{}: {e}", path.display())),
        }
    }

    fn add(
        &mut self,
        manufacturer: String,
        model: String,
        modes: Vec<EntryMode>,
        source: &str,
        path: &Path,
        warnings: &mut Vec<String>,
    ) {
        if manufacturer.trim().is_empty() || model.trim().is_empty() {
            return warnings.push(format!("{}: no manufacturer or model", path.display()));
        }
        self.index.insert(Entry {
            manufacturer,
            model,
            modes,
            source: source.into(),
            path: path.to_string_lossy().into_owned(),
        });
    }

    /// Number of fixture types listed.
    pub fn len(&self) -> usize {
        self.index.len()
    }

    /// LIB-14: at most 50, sorted.
    pub fn search(&self, query: &str) -> Vec<&Entry> {
        self.index.search(query, SEARCH_LIMIT)
    }

    pub fn manufacturers(&self, query: &str) -> Vec<Manufacturer> {
        self.index.manufacturers(query)
    }

    pub fn models(&self, manufacturer: Option<&str>, query: &str) -> (Vec<&Entry>, bool) {
        self.index.models(manufacturer, query, MODELS_LIMIT)
    }

    /// PAT-51: the entries an RDM device's labels name.
    pub fn rdm_matches(&self, manufacturer: &str, model: &str) -> Vec<&Entry> {
        self.index.rdm_matches(manufacturer, model)
    }

    pub fn entry(&self, manufacturer: &str, model: &str) -> Result<&Entry, String> {
        self.index
            .get(manufacturer, model)
            .ok_or_else(|| format!("no fixture '{manufacturer} {model}' in the library"))
    }

    /// Convert a bundled file: its profile and what happened to every channel.
    fn convert(&self, entry: &Entry) -> Result<qlcplus::Import, String> {
        let path = Path::new(&entry.path);
        let xml = fs::read_to_string(path).map_err(|e| format!("{}: {e}", entry.path))?;
        let rel = self
            .qlcplus_dir
            .as_deref()
            .and_then(|d| path.strip_prefix(d).ok())
            .unwrap_or(path);
        qlcplus::import(&xml, &format!("qlcplus:{}", rel.display())).map_err(|e| e.to_string())
    }

    /// LIB-10: the report of a bundled fixture; a user profile has none.
    pub fn import_report(&self, manufacturer: &str, model: &str) -> Result<ImportReport, String> {
        let entry = self.entry(manufacturer, model)?;
        if entry.source != "qlcplus" {
            let what = if entry.source == "builtin" {
                "built in"
            } else {
                "a user profile"
            };
            return Err(format!(
                "'{manufacturer} {model}' is {what}; it has no import report"
            ));
        }
        self.convert(entry).map(|i| i.report)
    }

    /// The profile to patch or edit: a bundled file is converted now, a user profile is read.
    pub fn profile(&self, manufacturer: &str, model: &str) -> Result<Profile, String> {
        let entry = self.entry(manufacturer, model)?;
        if entry.source == "qlcplus" {
            return self.convert(entry).map(|i| i.profile);
        }
        if entry.source == "builtin" {
            return Profile::from_json(GENERIC_DIMMER).map_err(|e| e.to_string());
        }
        let json = fs::read_to_string(&entry.path).map_err(|e| format!("{}: {e}", entry.path))?;
        Profile::from_json(&json).map_err(|e| format!("{}: {e}", entry.path))
    }

    /// LIB-12: validate, write `<manufacturer> - <model>.json` atomically, list it as a user profile.
    pub fn save_profile(&mut self, profile: &Profile) -> Result<(), String> {
        profile.validate().map_err(|e| e.to_string())?;
        if profile.manufacturer.trim().is_empty() || profile.model.trim().is_empty() {
            return Err("a profile needs a manufacturer and a model".into());
        }
        let json = serde_json::to_string_pretty(profile).map_err(|e| e.to_string())?;
        fs::create_dir_all(&self.user_dir)
            .map_err(|e| format!("{}: {e}", self.user_dir.display()))?;
        let path = self
            .user_dir
            .join(file_name(&profile.manufacturer, &profile.model));
        let tmp = path.with_extension("json.tmp");
        fs::write(&tmp, json)
            .and_then(|()| fs::rename(&tmp, &path))
            .map_err(|e| {
                let _ = fs::remove_file(&tmp);
                format!("{}: {e}", path.display())
            })?;
        self.index.insert(Entry {
            manufacturer: profile.manufacturer.clone(),
            model: profile.model.clone(),
            modes: profile.modes.iter().map(entry_mode).collect(),
            source: "user".into(),
            path: path.to_string_lossy().into_owned(),
        });
        Ok(())
    }

    /// LIB-44: keep the original `.gdtf` next to the profile it made (atomically), then save the
    /// profile naming it.
    pub fn save_gdtf(&mut self, profile: &Profile, gdtf: &[u8]) -> Result<(), String> {
        fs::create_dir_all(&self.user_dir)
            .map_err(|e| format!("{}: {e}", self.user_dir.display()))?;
        let name = format!("{}.gdtf", file_stem(&profile.manufacturer, &profile.model));
        let path = self.user_dir.join(&name);
        let tmp = path.with_extension("gdtf.tmp");
        fs::write(&tmp, gdtf)
            .and_then(|()| fs::rename(&tmp, &path))
            .map_err(|e| {
                let _ = fs::remove_file(&tmp);
                format!("{}: {e}", path.display())
            })?;
        let mut kept = profile.clone();
        kept.gdtf_file = Some(name);
        self.save_profile(&kept)
    }

    /// LIB-44: the kept file of this library profile, when importing it again gives the show's
    /// copy (`gdtf_file` and `source` left out). Any problem is `None`.
    pub fn kept_gdtf(&self, key: &str, show_copy: &Profile) -> Option<PathBuf> {
        const MAX: u64 = 100 * 1024 * 1024;
        let (manufacturer, model) = key.split_once('/')?;
        let entry = self.entry(manufacturer, model).ok()?;
        if entry.source != "user" {
            return None;
        }
        let stored = self.profile(manufacturer, model).ok()?;
        let name = format!("{}.gdtf", file_stem(manufacturer, model));
        if stored.gdtf_file.as_deref() != Some(name.as_str()) {
            return None;
        }
        let path = std::path::absolute(self.user_dir.join(&name)).ok()?;
        if fs::metadata(&path).ok()?.len() > MAX {
            return None;
        }
        let bytes = fs::read(&path).ok()?;
        let import =
            std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| gdtf::import(&bytes, "")))
                .ok()?
                .ok()?;
        let (mut a, mut b) = (import.profile, show_copy.clone());
        for p in [&mut a, &mut b] {
            p.gdtf_file = None;
            p.source = String::new();
        }
        (a == b).then_some(path)
    }

    /// LIB-41: remove a user profile (file, then index); what it hid is listed again.
    pub fn delete_profile(&mut self, manufacturer: &str, model: &str) -> Result<(), String> {
        let entry = self.entry(manufacturer, model)?;
        if entry.source != "user" {
            return Err(format!(
                "'{model}' is part of the library and cannot be deleted"
            ));
        }
        match fs::remove_file(&entry.path) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => {
                return Err(format!("{}: {e}", entry.path))
            }
            _ => {}
        }
        self.index.remove_user(manufacturer, model);
        Ok(())
    }

    /// LIB-42: save a copy of any entry as a user profile named `new_model`; never replaces.
    pub fn duplicate_profile(
        &mut self,
        manufacturer: &str,
        model: &str,
        new_model: &str,
    ) -> Result<(), String> {
        let mut copy = self.profile(manufacturer, model)?;
        let name = new_model.trim();
        if name.is_empty() {
            return Err("a copy needs a model name".into());
        }
        if self.index.get(manufacturer, name).is_some() {
            return Err(format!("'{name}' is already in the library"));
        }
        if self.user_dir.join(file_name(manufacturer, name)).exists() {
            return Err(format!("'{name}' would replace another profile's file"));
        }
        copy.model = name.to_string();
        copy.source = "user".into();
        copy.gdtf_file = None;
        self.save_profile(&copy)
    }

    /// LIB-11: build from a channel list and save it as a user profile.
    pub fn save_channel_list(&mut self, list: &ChannelList) -> Result<Profile, String> {
        let profile = channel_list::build(list).map_err(|e| e.to_string())?;
        self.save_profile(&profile)?;
        Ok(profile)
    }
}

/// LIB-19: a user profile's mode takes its footprint.
fn entry_mode(m: &cmdmx_core::profile::Mode) -> EntryMode {
    EntryMode {
        name: m.name.clone(),
        channels: m.footprint,
    }
}

/// `<manufacturer> - <model>.json` that always lands directly in the user folder: path
/// separators, `:` and control characters become `_`, and so does a leading dot.
// ponytail: two names that differ only in those characters share a file; add a suffix if it ever matters.
fn file_name(manufacturer: &str, model: &str) -> String {
    format!("{}.json", file_stem(manufacturer, model))
}

fn file_stem(manufacturer: &str, model: &str) -> String {
    let name: String = format!("{manufacturer} - {model}")
        .chars()
        .map(|c| {
            if matches!(c, '/' | '\\' | ':') || c.is_control() {
                '_'
            } else {
                c
            }
        })
        .collect();
    name.strip_prefix('.')
        .map_or(name.clone(), |rest| format!("_{rest}"))
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::indexing_slicing
)]
mod tests {
    use super::*;
    use cmdmx_core::attribute::AttributeGroup;
    use cmdmx_core::library::channel_list::{ChannelList, ChannelType};
    use std::path::{Path, PathBuf};

    /// The three church files of LIB-09 stand in for the bundled QLC+ set.
    fn qlcplus_dir() -> PathBuf {
        PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../tests/fixtures/qlcplus")
    }

    /// A fresh, empty user profiles folder per test.
    fn user_dir(test: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("cmdmx-lib-{test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    fn load(user: &Path) -> Library {
        Library::load(Some(&qlcplus_dir()), user).0
    }

    fn names(lib: &Library, query: &str) -> Vec<(String, String)> {
        lib.search(query)
            .into_iter()
            .map(|e| (e.manufacturer.clone(), e.source.clone()))
            .collect()
    }

    #[test]
    fn lib_13_indexes_bundled_files_without_a_user_folder() {
        let user = user_dir("index");
        let (lib, warnings) = Library::load(Some(&qlcplus_dir()), &user);
        assert!(warnings.is_empty(), "{warnings:?}");
        let all = lib.search("");
        assert_eq!(
            all.len(),
            4,
            "only *.qxf files count, plus the LIB-40 dimmer"
        );
        let shehds = lib.search("shehds 19x15");
        assert_eq!(shehds.len(), 1);
        let modes: Vec<(&str, u16)> = shehds[0]
            .modes
            .iter()
            .map(|m| (m.name.as_str(), m.channels))
            .collect();
        assert_eq!(modes, [("16 Channel", 16), ("24 Channel", 24)]);
        assert_eq!(shehds[0].source, "qlcplus");
        assert!(!user.exists(), "loading never creates the folder");
    }

    #[test]
    fn lib_19_a_user_profile_takes_each_modes_footprint() {
        let user = user_dir("footprint");
        let mut lib = load(&user);
        let list = ChannelList {
            manufacturer: "Showtec".into(),
            model: "LED Par 56 (church)".into(),
            mode: "3 Channel".into(),
            channels: vec![ChannelType::Red, ChannelType::Green, ChannelType::Blue],
        };
        lib.save_channel_list(&list).unwrap();
        let mode = |lib: &Library| {
            let (found, _) = lib.models(Some("Showtec"), "church");
            found
                .iter()
                .flat_map(|e| e.modes.iter().map(|m| (m.name.clone(), m.channels)))
                .collect::<Vec<_>>()
        };
        assert_eq!(mode(&lib), [("3 Channel".to_string(), 3)]);
        // Read back from the folder at the next start.
        assert_eq!(mode(&load(&user)), [("3 Channel".to_string(), 3)]);
        let (found, _) = lib.models(Some("Showtec"), "56");
        let qlc: Vec<(&str, u16)> = found
            .iter()
            .find(|e| e.model == "LED Par 56")
            .unwrap()
            .modes
            .iter()
            .map(|m| (m.name.as_str(), m.channels))
            .collect();
        assert_eq!(qlc, [("6 Channel", 6)]);
        let _ = std::fs::remove_dir_all(&user);
    }

    #[test]
    fn lib_20_21_browse_the_bundled_set() {
        let user = user_dir("browse");
        let lib = load(&user);
        let names: Vec<(String, usize)> = lib
            .manufacturers("")
            .into_iter()
            .map(|m| (m.name, m.models))
            .collect();
        assert_eq!(
            names,
            [
                ("Generic".into(), 1),
                ("Pro-Lights".into(), 1),
                ("Shehds".into(), 1),
                ("Showtec".into(), 1)
            ]
        );
        let (found, truncated) = lib.models(None, "par");
        assert!(!truncated);
        let models: Vec<&str> = found.iter().map(|e| e.model.as_str()).collect();
        assert_eq!(models, ["LumiPar 7QPro", "LED Par 56"]);
    }

    #[test]
    fn lib_13_missing_bundled_folder_is_a_warning_not_a_failure() {
        let user = user_dir("missing");
        let (lib, warnings) = Library::load(Some(Path::new("/nonexistent/qlcplus")), &user);
        assert_eq!(lib.search("").len(), 1, "only the LIB-40 dimmer");
        assert_eq!(warnings.len(), 1);
        let (lib, warnings) = Library::load(None, &user);
        assert_eq!(lib.search("").len(), 1, "only the LIB-40 dimmer");
        assert!(warnings.is_empty());
    }

    #[test]
    fn lib_14_import_report_and_profile_convert_on_pick() {
        let lib = load(&user_dir("pick"));
        let report = lib.import_report("Showtec", "LED Par 56").unwrap();
        assert_eq!(report.channels.len(), 6);
        let p = lib.profile("Pro-Lights", "LumiPar 7QPro").unwrap();
        assert_eq!(p.modes.len(), 3);
        assert!(lib.profile("Showtec", "Nope").is_err());
        assert!(lib.import_report("Nope", "Nope").is_err());
    }

    #[test]
    fn lib_11_channel_list_becomes_a_saved_user_profile() {
        let user = user_dir("channel-list");
        let mut lib = load(&user);
        let list = ChannelList {
            manufacturer: "U'King".into(),
            model: "RGBL Par".into(),
            mode: "4 Channel".into(),
            channels: vec![
                ChannelType::Red,
                ChannelType::Green,
                ChannelType::Blue,
                ChannelType::Lime,
            ],
        };
        let p = lib.save_channel_list(&list).unwrap();
        assert!(p.modes[0].virtual_dimmer);
        let file = user.join("U'King - RGBL Par.json");
        assert!(file.is_file(), "written as <manufacturer> - <model>.json");
        assert_eq!(
            names(&lib, "uking rgbl").len(),
            0,
            "words must match exactly"
        );
        assert_eq!(
            names(&lib, "u'king"),
            [("U'King".to_string(), "user".to_string())]
        );
        assert_eq!(lib.profile("U'King", "RGBL Par").unwrap(), p);
        assert!(
            lib.import_report("U'King", "RGBL Par").is_err(),
            "a user profile has no import report"
        );
        // It survives a restart.
        let again = load(&user);
        assert_eq!(again.profile("U'King", "RGBL Par").unwrap(), p);
        // A bad list writes nothing.
        let bad = ChannelList {
            channels: vec![ChannelType::Other {
                name: "M".into(),
                group: AttributeGroup::S,
                default: 2.0,
            }],
            model: "Bad".into(),
            ..list
        };
        assert!(lib.save_channel_list(&bad).is_err());
        assert!(!user.join("U'King - Bad.json").exists());
    }

    #[test]
    fn lib_12_edited_profile_saved_as_user_profile_wins() {
        let user = user_dir("edit");
        let mut lib = load(&user);
        let mut p = lib.profile("Showtec", "LED Par 56").unwrap();
        p.modes[0].attributes[2].name = "Program".into();
        lib.save_profile(&p).unwrap();
        assert_eq!(
            names(&lib, "showtec"),
            [("Showtec".to_string(), "user".to_string())]
        );
        assert_eq!(lib.profile("Showtec", "LED Par 56").unwrap(), p);
        let again = load(&user);
        assert_eq!(
            again.profile("Showtec", "LED Par 56").unwrap().modes[0].attributes[2].name,
            "Program"
        );
        // Invalid edits are refused (LIB-02) and nothing changes on disk.
        let mut bad = p.clone();
        bad.modes[0].attributes[0].channel = 99;
        assert!(lib.save_profile(&bad).is_err());
        assert_eq!(load(&user).profile("Showtec", "LED Par 56").unwrap(), p);
    }

    #[test]
    fn lib_12_unreadable_user_file_is_skipped_with_a_warning() {
        let user = user_dir("broken");
        std::fs::create_dir_all(&user).unwrap();
        std::fs::write(user.join("Broken - Thing.json"), "{ not json").unwrap();
        let (lib, warnings) = Library::load(Some(&qlcplus_dir()), &user);
        assert_eq!(lib.search("").len(), 4);
        assert!(
            warnings.iter().any(|w| w.contains("Broken - Thing.json")),
            "{warnings:?}"
        );
    }

    #[test]
    fn lib_12_file_names_cannot_escape_the_folder() {
        let user = user_dir("escape");
        let mut lib = load(&user);
        let list = ChannelList {
            manufacturer: "../../evil".into(),
            model: "a/b".into(),
            mode: "1".into(),
            channels: vec![ChannelType::Dimmer],
        };
        lib.save_channel_list(&list).unwrap();
        let files: Vec<_> = std::fs::read_dir(&user).unwrap().flatten().collect();
        assert_eq!(files.len(), 1, "written inside the user folder");
        assert!(lib.profile("../../evil", "a/b").is_ok());
    }

    #[test]
    fn lib_40_the_dimmer_is_there_without_the_qlcplus_folder() {
        let (lib, warnings) = Library::load(None, &user_dir("dimmer-find"));
        assert!(warnings.is_empty(), "{warnings:?}");
        for query in ["dimmer", "generic", "generic dimmer", "GENERIC DIMMER"] {
            let found = lib.search(query);
            assert_eq!(found.len(), 1, "{query}");
            assert_eq!(
                (found[0].manufacturer.as_str(), found[0].model.as_str()),
                ("Generic", "Dimmer")
            );
            assert_eq!(found[0].source, "builtin");
            let modes: Vec<(&str, u16)> = found[0]
                .modes
                .iter()
                .map(|m| (m.name.as_str(), m.channels))
                .collect();
            assert_eq!(modes, [("1 channel", 1), ("2 channel 16-bit", 2)]);
        }
    }

    #[test]
    fn lib_40_the_profile_maps_as_a_channel_list_does() {
        let lib = load(&user_dir("dimmer-profile"));
        let p = lib.profile("Generic", "Dimmer").unwrap();
        assert_eq!(p.source, "builtin");
        let listed = |mode: &str, channels: Vec<ChannelType>| {
            channel_list::build(&ChannelList {
                manufacturer: "Generic".into(),
                model: "Dimmer".into(),
                mode: mode.into(),
                channels,
            })
            .unwrap()
            .modes
        };
        let mut modes = listed("1 channel", vec![ChannelType::Dimmer]);
        modes.extend(listed(
            "2 channel 16-bit",
            vec![ChannelType::Dimmer, ChannelType::DimmerFine],
        ));
        assert_eq!(p.modes, modes);
    }

    #[test]
    fn lib_40_a_user_copy_hides_it_and_never_overwrites_it() {
        let user = user_dir("dimmer-copy");
        let mut lib = load(&user);
        assert!(!lib.has_user_profile("Generic", "Dimmer"));
        let mut copy = lib.profile("Generic", "Dimmer").unwrap();
        copy.modes[0].attributes[0].name = "Intensity".into();
        lib.save_profile(&copy).unwrap();
        assert!(user.join("Generic - Dimmer.json").is_file());
        let hidden = |lib: &Library| names(lib, "generic dimmer");
        let as_user = [("Generic".to_string(), "user".to_string())];
        assert_eq!(hidden(&lib), as_user);
        assert_eq!(lib.profile("Generic", "Dimmer").unwrap(), copy);
        // After a restart the user copy still wins, with or without the QLC+ folder.
        assert_eq!(hidden(&load(&user)), as_user);
        let (again, _) = Library::load(None, &user);
        assert_eq!(again.profile("Generic", "Dimmer").unwrap(), copy);
        // Remove the copy and the built-in one is back, untouched.
        std::fs::remove_file(user.join("Generic - Dimmer.json")).unwrap();
        let back = load(&user);
        assert_eq!(
            hidden(&back),
            [("Generic".to_string(), "builtin".to_string())]
        );
        assert_eq!(
            back.profile("Generic", "Dimmer").unwrap().modes[0].attributes[0].name,
            "Dimmer"
        );
        let _ = std::fs::remove_dir_all(&user);
    }

    const PAR: (&str, &str) = ("Showtec", "LED Par 56");

    /// A user copy of the bundled Showtec par under its own name, so it hides the QLC+ entry.
    fn hide_par(lib: &mut Library) -> Profile {
        let mut copy = lib.profile(PAR.0, PAR.1).unwrap();
        copy.source = "user".into();
        copy.modes[0].attributes[0].name = "Intensity".into();
        lib.save_profile(&copy).unwrap();
        copy
    }

    fn source(lib: &Library, model: &str) -> Vec<String> {
        lib.models(Some(PAR.0), model)
            .0
            .into_iter()
            .map(|e| e.source.clone())
            .collect()
    }

    #[test]
    fn lib_41_delete_removes_the_file_and_the_hidden_entry_is_listed_again() {
        let user = user_dir("delete");
        let mut lib = load(&user);
        hide_par(&mut lib);
        // A second save over the user copy must not lose what it hides.
        hide_par(&mut lib);
        let file = user.join("Showtec - LED Par 56.json");
        assert!(file.is_file());
        assert_eq!(source(&lib, PAR.1), ["user"]);
        lib.delete_profile(PAR.0, PAR.1).unwrap();
        assert!(!file.exists());
        assert_eq!(source(&lib, PAR.1), ["qlcplus"]);
        assert_eq!(
            lib.profile(PAR.0, PAR.1).unwrap().modes[0].attributes[0].name,
            load(&user_dir("delete-ref"))
                .profile(PAR.0, PAR.1)
                .unwrap()
                .modes[0]
                .attributes[0]
                .name
        );
        let _ = std::fs::remove_dir_all(&user);
    }

    #[test]
    fn lib_41_delete_after_a_restart_also_brings_the_hidden_entry_back() {
        let user = user_dir("delete-restart");
        hide_par(&mut load(&user));
        let mut lib = load(&user);
        assert_eq!(source(&lib, PAR.1), ["user"]);
        lib.delete_profile(PAR.0, PAR.1).unwrap();
        assert_eq!(source(&lib, PAR.1), ["qlcplus"]);
        let _ = std::fs::remove_dir_all(&user);
    }

    #[test]
    fn lib_41_delete_of_a_copy_of_the_builtin_dimmer_brings_it_back() {
        let user = user_dir("delete-builtin");
        let mut lib = load(&user);
        let copy = lib.profile("Generic", "Dimmer").unwrap();
        lib.save_profile(&copy).unwrap();
        assert!(lib.has_user_profile("Generic", "Dimmer"));
        lib.delete_profile("Generic", "Dimmer").unwrap();
        assert_eq!(
            names(&lib, "generic dimmer"),
            [("Generic".to_string(), "builtin".to_string())]
        );
        let _ = std::fs::remove_dir_all(&user);
    }

    #[test]
    fn lib_41_a_user_profile_that_hid_nothing_goes_entirely() {
        let user = user_dir("delete-plain");
        let mut lib = load(&user);
        lib.duplicate_profile(PAR.0, PAR.1, "Kerk Par").unwrap();
        lib.delete_profile(PAR.0, "Kerk Par").unwrap();
        assert!(source(&lib, "Kerk Par").is_empty());
        assert!(lib.profile(PAR.0, "Kerk Par").is_err());
        let _ = std::fs::remove_dir_all(&user);
    }

    #[test]
    fn lib_41_bundled_entries_and_unknown_names_refuse() {
        let user = user_dir("delete-refused");
        let mut lib = load(&user);
        for (manufacturer, model) in [PAR, ("Generic", "Dimmer")] {
            let e = lib.delete_profile(manufacturer, model).unwrap_err();
            assert!(
                e.contains("part of the library") && e.contains(model),
                "{e}"
            );
        }
        assert_eq!(source(&lib, PAR.1), ["qlcplus"]);
        assert!(lib.delete_profile("No", "Such").is_err());
    }

    #[test]
    fn lib_42_a_copy_of_any_entry_is_a_user_profile_under_the_same_manufacturer() {
        let user = user_dir("duplicate");
        let mut lib = load(&user);
        lib.duplicate_profile(PAR.0, PAR.1, "Kerk Par").unwrap();
        assert!(user.join("Showtec - Kerk Par.json").is_file());
        assert_eq!(source(&lib, "Kerk Par"), ["user"]);
        let (original, copy) = (
            lib.profile(PAR.0, PAR.1).unwrap(),
            lib.profile(PAR.0, "Kerk Par").unwrap(),
        );
        assert_eq!(
            (copy.model.as_str(), copy.source.as_str()),
            ("Kerk Par", "user")
        );
        assert_eq!(copy.modes, original.modes);
        assert_eq!(source(&lib, PAR.1), ["qlcplus"], "the original stays");
        // A built-in entry and a user entry can be copied too.
        lib.duplicate_profile("Generic", "Dimmer", "Kerk Dimmer")
            .unwrap();
        lib.duplicate_profile(PAR.0, "Kerk Par", "Kerk Par 2")
            .unwrap();
        assert_eq!(source(&lib, "Kerk Par 2"), ["user"]);
        let _ = std::fs::remove_dir_all(&user);
    }

    #[test]
    fn lib_42_a_taken_or_empty_name_refuses_and_replaces_nothing() {
        let user = user_dir("duplicate-refused");
        let mut lib = load(&user);
        lib.duplicate_profile(PAR.0, PAR.1, "Kerk Par").unwrap();
        let file = user.join("Showtec - Kerk Par.json");
        let before = std::fs::read(&file).unwrap();
        for taken in ["Kerk Par", PAR.1] {
            let e = lib.duplicate_profile(PAR.0, PAR.1, taken).unwrap_err();
            assert!(e.contains(taken), "{e}");
        }
        for empty in ["", "   "] {
            assert!(lib.duplicate_profile(PAR.0, PAR.1, empty).is_err());
        }
        // Another name that would land in the same file must not replace it either.
        lib.duplicate_profile(PAR.0, PAR.1, "Kerk_Par").unwrap();
        let shared = user.join("Showtec - Kerk_Par.json");
        let before_shared = std::fs::read(&shared).unwrap();
        assert!(lib.duplicate_profile(PAR.0, PAR.1, "Kerk:Par").is_err());
        assert_eq!(std::fs::read(&shared).unwrap(), before_shared);
        assert_eq!(std::fs::read(&file).unwrap(), before);
        assert!(lib.duplicate_profile("No", "Such", "Copy").is_err());
        let _ = std::fs::remove_dir_all(&user);
    }

    #[test]
    fn lib_40_it_has_no_import_report_and_is_not_called_a_user_profile() {
        let lib = load(&user_dir("dimmer-report"));
        let e = lib.import_report("Generic", "Dimmer").unwrap_err();
        assert!(e.contains("built in") && !e.contains("user profile"), "{e}");
    }

    // LIB-44: the kept GDTF file. `Generic@RGBW8@test.gdtf` is not named after the profile's stem.
    const RGBW: (&str, &str) = ("Generic", "Generic RGBW 8-bit");
    const RGBW_KEY: &str = "Generic/Generic RGBW 8-bit";
    const RGBW_KEPT: &str = "Generic - Generic RGBW 8-bit.gdtf";

    fn gdtf_path(name: &str) -> String {
        PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .join("../../../tests/fixtures/gdtf")
            .join(name)
            .to_string_lossy()
            .into_owned()
    }

    /// Import the RGBW test file the way `library.import_gdtf` does; the profile as imported.
    fn import_rgbw(lib: &mut Library) -> Profile {
        let (import, bytes) = read_gdtf(&gdtf_path("Generic@RGBW8@test.gdtf")).unwrap();
        lib.save_gdtf(&import.profile, &bytes).unwrap();
        import.profile
    }

    /// What the show holds after a patch: the profile as imported, without a file (LIB-44).
    fn show_copy(p: &Profile) -> Profile {
        let mut copy = p.clone();
        copy.gdtf_file = None;
        copy
    }

    #[test]
    fn lib_44_an_import_keeps_the_file_next_to_its_profile() {
        let user = user_dir("gdtf-keep");
        let mut lib = load(&user);
        import_rgbw(&mut lib);
        let original = std::fs::read(gdtf_path("Generic@RGBW8@test.gdtf")).unwrap();
        assert_eq!(std::fs::read(user.join(RGBW_KEPT)).unwrap(), original);
        assert!(user.join("Generic - Generic RGBW 8-bit.json").is_file());
        let p = lib.profile(RGBW.0, RGBW.1).unwrap();
        assert_eq!(p.gdtf_file.as_deref(), Some(RGBW_KEPT));
        let names: Vec<String> = std::fs::read_dir(&user)
            .unwrap()
            .flatten()
            .map(|f| f.file_name().to_string_lossy().into_owned())
            .collect();
        assert_eq!(names.len(), 2, "no temp file left: {names:?}");
        let _ = std::fs::remove_dir_all(&user);
    }

    #[test]
    fn lib_44_a_reimport_replaces_the_file_and_the_profile() {
        let user = user_dir("gdtf-replace");
        let mut lib = load(&user);
        let first = import_rgbw(&mut lib);
        let mut other = first.clone();
        other.modes[0].name = "Other".into();
        lib.save_gdtf(&other, b"another file").unwrap();
        assert_eq!(
            std::fs::read(user.join(RGBW_KEPT)).unwrap(),
            b"another file"
        );
        let p = lib.profile(RGBW.0, RGBW.1).unwrap();
        assert_eq!(p.modes[0].name, "Other");
        assert_eq!(p.gdtf_file.as_deref(), Some(RGBW_KEPT));
        let _ = std::fs::remove_dir_all(&user);
    }

    #[test]
    fn lib_44_a_qlcplus_profile_has_no_file_and_its_json_no_field() {
        let user = user_dir("gdtf-qlcplus");
        let mut lib = load(&user);
        let p = lib.profile(PAR.0, PAR.1).unwrap();
        assert_eq!(p.gdtf_file, None);
        lib.save_profile(&p).unwrap();
        let json = std::fs::read_to_string(user.join("Showtec - LED Par 56.json")).unwrap();
        assert!(!json.contains("gdtf_file"), "{json}");
        assert!(!std::fs::read_dir(&user)
            .unwrap()
            .flatten()
            .any(|f| f.path().extension().is_some_and(|x| x == "gdtf")));
        assert_eq!(lib.kept_gdtf(&format!("{}/{}", PAR.0, PAR.1), &p), None);
        let _ = std::fs::remove_dir_all(&user);
    }

    #[test]
    fn lib_44_a_model_with_dots_and_slashes_stays_in_the_folder() {
        let user = user_dir("gdtf-escape");
        let mut lib = load(&user);
        let (import, bytes) = read_gdtf(&gdtf_path("Generic@RGBW8@test.gdtf")).unwrap();
        let mut p = import.profile;
        p.manufacturer = ".hidden".into();
        p.model = "../x".into();
        lib.save_gdtf(&p, &bytes).unwrap();
        assert!(user.join("_hidden - .._x.gdtf").is_file());
        assert!(user.join("_hidden - .._x.json").is_file());
        assert_eq!(std::fs::read_dir(&user).unwrap().count(), 2);
        assert_eq!(
            lib.profile(".hidden", "../x").unwrap().gdtf_file.as_deref(),
            Some("_hidden - .._x.gdtf")
        );
        let _ = std::fs::remove_dir_all(&user);
    }

    #[test]
    fn lib_44_the_shows_copy_as_imported_matches_its_kept_file() {
        let user = user_dir("gdtf-match");
        let mut lib = load(&user);
        let imported = import_rgbw(&mut lib);
        // The source names the original file, `gdtf:Generic@RGBW8@test.gdtf`; the kept file has
        // the stem's name, so `source` is left out of the match.
        assert_eq!(imported.source, "gdtf:Generic@RGBW8@test.gdtf");
        assert_eq!(
            lib.kept_gdtf(RGBW_KEY, &show_copy(&imported)),
            Some(user.join(RGBW_KEPT))
        );
        let _ = std::fs::remove_dir_all(&user);
    }

    #[test]
    fn lib_44_a_copy_from_before_a_reimport_an_edited_copy_and_a_duplicate_do_not_match() {
        let user = user_dir("gdtf-mismatch");
        let mut lib = load(&user);
        let imported = import_rgbw(&mut lib);
        let before = show_copy(&imported);

        // An edited copy (LIB-12, LIB-25): one default changed.
        let mut edited = before.clone();
        edited.modes[0].attributes[0].default = 0.5;
        assert_eq!(lib.kept_gdtf(RGBW_KEY, &edited), None);

        // A duplicate (LIB-42): its key has no kept file of its own, and it names none.
        lib.duplicate_profile(RGBW.0, RGBW.1, "Kerk RGBW").unwrap();
        let dup = lib.profile(RGBW.0, "Kerk RGBW").unwrap();
        assert_eq!(dup.gdtf_file, None);
        assert_eq!(lib.kept_gdtf("Generic/Kerk RGBW", &dup), None);
        // Nor does a duplicate's copy stand for the original's file.
        let mut dup_copy = show_copy(&dup);
        dup_copy.model = RGBW.1.into();
        assert_ne!(dup_copy, before);

        // A re-import with other modes: the kept file now imports to other modes than the
        // copy the show took before, which is this copy against that file.
        let mut renamed = before.clone();
        renamed.modes[0].name = "Other".into();
        assert_eq!(lib.kept_gdtf(RGBW_KEY, &renamed), None);
        let _ = std::fs::remove_dir_all(&user);
    }

    #[test]
    fn lib_44_a_profile_saved_without_an_import_has_no_kept_file() {
        let user = user_dir("gdtf-none");
        let mut lib = load(&user);
        let (import, _) = read_gdtf(&gdtf_path("Generic@RGBW8@test.gdtf")).unwrap();
        lib.save_profile(&import.profile).unwrap();
        assert_eq!(lib.kept_gdtf(RGBW_KEY, &show_copy(&import.profile)), None);
        assert_eq!(lib.kept_gdtf("No/Such", &import.profile), None);
        let _ = std::fs::remove_dir_all(&user);
    }
}
