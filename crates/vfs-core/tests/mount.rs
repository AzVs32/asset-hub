use vfs_core::{Mount, MountId, VirtualPath};
use vfs_storage::{MAX_PATH_BYTES, StorageInstanceId, StoragePath, StoragePathError};

#[test]
fn mounts_of_one_instance_get_distinct_ids_and_default_to_its_root()
-> Result<(), Box<dyn std::error::Error>> {
    let storage_id = StorageInstanceId::new();
    let root = Mount::builder()
        .mount_point(VirtualPath::root())
        .storage_id(storage_id)
        .build();
    let alias = Mount::builder()
        .mount_point("/archive".parse()?)
        .storage_id(storage_id)
        .build();

    assert_ne!(root.id(), alias.id());
    assert_eq!(root.storage_id(), storage_id);
    assert_eq!(alias.storage_id(), storage_id);
    assert!(root.storage_path().is_root());
    assert_eq!(
        root.resolve(&VirtualPath::root())?,
        Some(StoragePath::root())
    );
    assert_eq!(
        alias.resolve(&"/archive".parse()?)?,
        Some(StoragePath::root())
    );

    let expected = Some("docs/report".parse()?);
    assert_eq!(root.resolve(&"/docs/report".parse()?)?, expected);
    assert_eq!(alias.resolve(&"/archive/docs/report".parse()?)?, expected);
    Ok(())
}

#[test]
fn restoring_a_mount_preserves_its_saved_id() -> Result<(), Box<dyn std::error::Error>> {
    let id = MountId::new();
    let saved = id.to_string();
    let restored = Mount::builder()
        .id(saved.parse()?)
        .mount_point("/docs".parse()?)
        .storage_id(StorageInstanceId::new())
        .build();

    assert_eq!(restored.id(), id);
    assert_eq!(MountId::try_from(saved)?, id);
    Ok(())
}

#[test]
fn empty_mount_ids_are_rejected() {
    assert!("".parse::<MountId>().is_err());
    assert!(MountId::try_from("").is_err());
}

#[test]
fn subdirectory_mount_resolves_only_whole_segment_matches() -> Result<(), Box<dyn std::error::Error>>
{
    let mount = Mount::builder()
        .mount_point("/media/photos".parse()?)
        .storage_id(StorageInstanceId::new())
        .storage_path("public/images".parse()?)
        .build();

    assert_eq!(mount.mount_point().as_str(), "/media/photos");
    assert_eq!(
        mount.resolve(mount.mount_point())?,
        Some("public/images".parse()?)
    );
    assert_eq!(
        mount.resolve(&"/media/photos/旅行/海边.jpg".parse()?)?,
        Some("public/images/旅行/海边.jpg".parse()?)
    );
    for outside in ["/", "/media", "/media/photos-old/a.jpg", "/other/photos"] {
        assert_eq!(mount.resolve(&outside.parse()?)?, None, "{outside}");
    }
    Ok(())
}

#[test]
fn resolving_a_subdirectory_counts_the_storage_prefix_toward_the_limit()
-> Result<(), Box<dyn std::error::Error>> {
    let mount = Mount::builder()
        .mount_point(VirtualPath::root())
        .storage_id(StorageInstanceId::new())
        .storage_path("ab".parse()?)
        .build();
    let path = "/a".repeat((MAX_PATH_BYTES - "ab".len()) / 2);
    let exact = format!("ab{path}");
    assert_eq!(exact.len(), MAX_PATH_BYTES);
    assert_eq!(mount.resolve(&path.parse()?)?, Some(exact.parse()?));
    assert_eq!(
        mount.resolve(&format!("{path}x").parse()?),
        Err(StoragePathError::TooLong)
    );
    Ok(())
}
