//! One-time moves of on-disk state, run before anything reads it.
//!
//! Two of them:
//!
//! - **Pre-rename directories.** Pulse 3.0 renamed the on-disk identity: the
//!   config, data and cache folders went from `pawse` to `pulse-music`
//!   (`~/.config/pulse` belongs to PulseAudio, so the plain name was not
//!   available). Existing installs would otherwise start empty — losing the
//!   settings file and, more importantly, the scanned library database.
//! - **Into a portable install.** 5.9 runs from an AppImage and keeps its data
//!   beside the image. A user upgrading from a 5.8 package has their library in
//!   `~/.local/share/pulse-music`, and a first run that ignores it looks exactly
//!   like a fresh install.
//!
//! Guardrails, in order of importance:
//! - **Never overwrite.** A move happens only when the destination is absent.
//! - **Never delete.** If a move fails, the source is left exactly as it was.
//! - **Idempotent.** Running it again after a successful move is a no-op.
//!
//! The portable migration copies rather than moves, for the same reason: the
//! old directories stay exactly as they were, so a migration that half-fails
//! cannot cost anyone their library.

use std::path::{Path, PathBuf};

/// Legacy directory name and its replacement, applied under each base folder.
const RENAMES: &[(&str, &str)] = &[("pawse", "pulse-music")];

/// Move the legacy directories if they are still around. Called once, at the
/// very start of `main`, before anything reads settings or the library.
pub fn migrate_legacy_dirs() {
    for (old, new) in RENAMES {
        for base in [dirs::config_dir(), dirs::data_dir(), dirs::cache_dir()]
            .into_iter()
            .flatten()
        {
            migrate_one(&base, old, new);
        }
    }
}

fn migrate_one(base: &Path, old: &str, new: &str) {
    let from = base.join(old);
    let to = base.join(new);
    if !from.is_dir() || to.exists() {
        return;
    }
    match std::fs::rename(&from, &to) {
        Ok(()) => log::info!("migrated {} -> {}", from.display(), to.display()),
        Err(err) => log::warn!(
            "could not migrate {} to {}: {err}; leaving it in place",
            from.display(),
            to.display()
        ),
    }
}

/// Require a choice when both profiles already have a library.
pub fn conflict() -> Option<(PathBuf, PathBuf)> {
    let root = crate::paths::portable_root()?;
    let platform = dirs::data_dir()?.join("pulse-music/library.db");
    let portable = root.join("library.db");
    (platform.is_file()
        && portable.is_file()
        && !root.join("use-portable-library").exists()
        && !root.join("use-imported-library").exists()
        && platform.canonicalize().ok() != portable.canonicalize().ok())
    .then_some((root, platform))
}

/// Import into a separate directory. A failed import leaves both originals intact.
pub fn choose_library(root: &Path, platform: Option<&Path>) -> anyhow::Result<()> {
    if let Some(source) = platform {
        let imported = root.join("imported");
        // Keep database-local IDs (queue, navigation and lyric preferences)
        // paired with the profile they were saved in.
        let staging = tempfile::Builder::new()
            .prefix(".pulse-import-")
            .tempdir_in(root)?;
        crate::portable::copy_database(source, &staging.path().join("library.db"))?;
        if let Some(config) = dirs::config_dir() {
            let settings = config.join("pulse-music/settings.json");
            if settings.try_exists()? {
                std::fs::copy(settings, staging.path().join("settings.json"))?;
            }
        }
        use rustix::fs::{CWD, RenameFlags, renameat_with};
        renameat_with(CWD, staging.path(), CWD, &imported, RenameFlags::NOREPLACE)?;
        std::fs::File::create_new(root.join("use-imported-library"))?;
    } else {
        std::fs::File::create_new(root.join("use-portable-library"))?;
    }
    Ok(())
}

pub fn prepare() -> anyhow::Result<()> {
    if let Some(root) = crate::paths::env_root() {
        return validate_selection(&root);
    }
    migrate_legacy_dirs();
    let Some(root) = crate::paths::portable_root() else {
        return Ok(());
    };
    validate_selection(&root)?;
    if let Some((_, platform)) = conflict() {
        anyhow::bail!(
            "Two libraries found. Keep the portable library or import a separate copy of {}. Both originals are preserved. Restart after choosing.",
            platform.display()
        );
    }
    if root.join("use-imported-library").is_file() || root.join("use-portable-library").is_file() {
        return Ok(());
    }
    let sources: Vec<_> = [dirs::config_dir(), dirs::data_dir()]
        .into_iter()
        .flatten()
        .map(|base| base.join("pulse-music"))
        .collect();
    copy_into_portable(&root, &sources)
}

fn validate_selection(root: &Path) -> anyhow::Result<()> {
    let imported = root.join("use-imported-library");
    let local = root.join("use-portable-library");
    let selected = imported.try_exists()?;
    let kept = local.try_exists()?;
    anyhow::ensure!(
        !(selected && kept),
        "Conflicting library choices in {}. Both databases were preserved.",
        root.display()
    );
    if selected {
        anyhow::ensure!(
            imported.is_file() && root.join("imported/library.db").is_file(),
            "The selected imported library is missing or inaccessible."
        );
    } else if kept {
        anyhow::ensure!(
            local.is_file() && root.join("library.db").is_file(),
            "The selected portable library is missing or inaccessible."
        );
    } else {
        anyhow::ensure!(
            !root.join("imported/library.db").try_exists()?,
            "An unfinished import exists in {}. Preserve it before retrying.",
            root.display()
        );
    }
    Ok(())
}

fn copy_into_portable(root: &Path, sources: &[PathBuf]) -> anyhow::Result<()> {
    if root.join("library.db").try_exists()? {
        return Ok(());
    }
    for source in sources {
        let settings = source.join("settings.json");
        if settings.is_file() && !root.join("settings.json").try_exists()? {
            let mut file = tempfile::NamedTempFile::new_in(root)?;
            std::io::copy(&mut std::fs::File::open(settings)?, &mut file)?;
            file.persist_noclobber(root.join("settings.json"))?;
        }
    }
    for source in sources {
        let from = source.join("library.db");
        if from.try_exists()? {
            crate::portable::copy_database(&from, &root.join("library.db"))?;
            choose_library(root, None)?;
            break;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn profile_paths_and_conflict_resolution() {
        // Run in a fresh test process: changing process-wide env while other
        // tests use SQLite would make this test race them.
        if std::env::var_os("PULSE_STORAGE_FIXTURE_CHILD").is_none() {
            let dir = tempfile::tempdir().unwrap();
            for mode in ["native", "appimage", "override"] {
                let mut child = std::process::Command::new(std::env::current_exe().unwrap());
                child
                    .args([
                        "--exact",
                        "legacy_migration::tests::profile_paths_and_conflict_resolution",
                    ])
                    .env("PULSE_STORAGE_FIXTURE_CHILD", dir.path())
                    .env("XDG_DATA_HOME", dir.path().join("share"))
                    .env("XDG_CONFIG_HOME", dir.path().join("config"))
                    .env("XDG_CACHE_HOME", dir.path().join("cache"))
                    .env_remove("APPIMAGE")
                    .env_remove("PULSE_HOME");
                if mode != "native" {
                    child.env("APPIMAGE", dir.path().join("portable/Pulse.AppImage"));
                }
                if mode == "override" {
                    child.env("PULSE_HOME", dir.path().join("explicit"));
                }
                assert!(child.status().unwrap().success(), "{mode}");
            }
            return;
        }
        let dir = PathBuf::from(std::env::var_os("PULSE_STORAGE_FIXTURE_CHILD").unwrap());
        let platform = dir.join("share/pulse-music");
        let portable = dir.join("portable/data");
        let db = platform.join("library.db");
        if crate::paths::env_root().is_some() {
            prepare().unwrap();
            assert_eq!(crate::paths::library_dir().unwrap(), dir.join("explicit"));
            assert_eq!(crate::paths::cache_dir(), dir.join("explicit/cache"));
        } else if std::env::var_os("APPIMAGE").is_none() {
            assert_eq!(crate::paths::library_dir().unwrap(), platform);
            std::fs::create_dir_all(platform).unwrap();
            let conn = rusqlite::Connection::open(db).unwrap();
            conn.execute_batch("CREATE TABLE test(value INTEGER); INSERT INTO test VALUES (8)")
                .unwrap();
        } else {
            std::fs::create_dir_all(&portable).unwrap();
            let local = portable.join("library.db");
            std::fs::write(&local, b"keep this copy").unwrap();
            let settings = dir.join("config/pulse-music/settings.json");
            std::fs::create_dir_all(settings.parent().unwrap()).unwrap();
            std::fs::write(settings, "system").unwrap();
            std::fs::write(portable.join("settings.json"), "local").unwrap();
            assert!(prepare().is_err());
            assert_eq!(conflict(), Some((portable.clone(), db.clone())));
            choose_library(&portable, Some(&db)).unwrap();
            prepare().unwrap();
            assert_eq!(std::fs::read(local).unwrap(), b"keep this copy");
            assert_eq!(
                crate::paths::library_dir().unwrap(),
                portable.join("imported")
            );
            assert_eq!(
                crate::paths::config_dir().unwrap(),
                portable.join("imported")
            );
            assert_eq!(
                std::fs::read_to_string(portable.join("imported/settings.json")).unwrap(),
                "system"
            );
            assert_eq!(
                std::fs::read_to_string(portable.join("settings.json")).unwrap(),
                "local"
            );
            std::fs::File::create_new(portable.join("use-portable-library")).unwrap();
            assert!(prepare().is_err());
            assert!(db.exists());
        }
    }

    fn tmp_base(name: &str) -> std::path::PathBuf {
        let dir =
            std::env::temp_dir().join(format!("pulse-migration-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn moves_a_legacy_dir_into_place() {
        let base = tmp_base("moves");
        let src = base.join("pawse");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::write(src.join("settings.json"), "{}").unwrap();

        migrate_one(&base, "pawse", "pulse-music");

        assert!(!src.exists(), "legacy dir should be gone");
        assert!(
            base.join("pulse-music/settings.json").is_file(),
            "settings should have moved across"
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn never_clobbers_an_existing_destination() {
        let base = tmp_base("clobber");
        let src = base.join("pawse");
        let dst = base.join("pulse-music");
        std::fs::create_dir_all(&src).unwrap();
        std::fs::create_dir_all(&dst).unwrap();
        std::fs::write(src.join("settings.json"), "old").unwrap();
        std::fs::write(dst.join("settings.json"), "new").unwrap();

        migrate_one(&base, "pawse", "pulse-music");

        assert_eq!(
            std::fs::read_to_string(dst.join("settings.json")).unwrap(),
            "new",
            "destination must not be overwritten"
        );
        assert!(src.exists(), "source must be left alone");
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn is_a_noop_when_nothing_to_migrate() {
        let base = tmp_base("noop");
        migrate_one(&base, "pawse", "pulse-music");
        assert!(!base.join("pulse-music").exists());
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Upgrading from the 5.8 package must not look like a fresh install: the
    /// library and the settings come across into the portable folder.
    #[test]
    fn a_platform_install_is_copied_into_the_portable_folder() {
        let base = tmp_base("portable");
        let config = base.join("config/pulse-music");
        let data = base.join("data/pulse-music");
        let portable = base.join("Applications/Pulse/data");
        std::fs::create_dir_all(&config).unwrap();
        std::fs::create_dir_all(&data).unwrap();
        std::fs::create_dir_all(&portable).unwrap();
        std::fs::write(config.join("settings.json"), "{\"theme\":\"Nord\"}").unwrap();
        let live = rusqlite::Connection::open(data.join("library.db")).unwrap();
        live.execute_batch("PRAGMA journal_mode=WAL; CREATE TABLE songs(id INTEGER); INSERT INTO songs VALUES(42);").unwrap();

        copy_into_portable(&portable, &[config.clone(), data.clone()]).unwrap();

        assert_eq!(
            std::fs::read_to_string(portable.join("settings.json")).unwrap(),
            "{\"theme\":\"Nord\"}"
        );
        assert_eq!(
            rusqlite::Connection::open(portable.join("library.db"))
                .unwrap()
                .query_row("SELECT id FROM songs", [], |r| r.get::<_, i64>(0))
                .unwrap(),
            42
        );
        assert!(
            config.join("settings.json").is_file() && data.join("library.db").is_file(),
            "the platform copies must be left in place"
        );
        let _ = std::fs::remove_dir_all(&base);
    }

    /// Once the portable folder has its own state, the platform layout is no
    /// longer consulted — otherwise a stale copy would overwrite live data.
    #[test]
    fn a_portable_folder_that_already_has_state_is_left_alone() {
        let base = tmp_base("portable-existing");
        let data = base.join("data/pulse-music");
        let portable = base.join("Applications/Pulse/data");
        std::fs::create_dir_all(&data).unwrap();
        std::fs::create_dir_all(&portable).unwrap();
        std::fs::write(data.join("library.db"), "old library").unwrap();
        std::fs::write(portable.join("library.db"), "current library").unwrap();

        copy_into_portable(&portable, &[data]).unwrap();

        assert_eq!(
            std::fs::read_to_string(portable.join("library.db")).unwrap(),
            "current library"
        );
        let _ = std::fs::remove_dir_all(&base);
    }
}
