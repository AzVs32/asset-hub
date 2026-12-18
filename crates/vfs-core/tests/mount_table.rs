use std::collections::HashSet;
use vfs_core::{Mount, MountTable, MountTableError, VirtualPath, VirtualPathError};
use vfs_storage::{MAX_PATH_BYTES, StorageInstanceId, StoragePathError};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn mount_at(point: &str) -> Result<Mount, VirtualPathError> {
    Ok(Mount::builder()
        .mount_point(point.parse()?)
        .storage_id(StorageInstanceId::new())
        .build())
}

#[test]
fn rejected_registrations_leave_both_indexes_unchanged() -> TestResult {
    let mut table = MountTable::new();
    let original = mount_at("/docs")?;
    let id = table.register(original.clone())?;
    assert_eq!(id, original.id());

    let other_point = VirtualPath::try_from("/other")?;
    let duplicate_id = Mount::builder()
        .id(id)
        .mount_point(other_point.clone())
        .storage_id(StorageInstanceId::new())
        .build();
    assert_eq!(
        table.register(duplicate_id),
        Err(MountTableError::DuplicateMountId(id))
    );
    assert_eq!(table.get_at(&other_point), None);

    let duplicate_point = mount_at("/docs")?;
    let rejected_id = duplicate_point.id();
    assert_eq!(
        table.register(duplicate_point),
        Err(MountTableError::DuplicateMountPoint("/docs".parse()?))
    );
    assert_eq!(table.get(rejected_id), None);
    assert_eq!(table.get(id), Some(&original));
    assert_eq!(table.get_at(original.mount_point()), Some(&original));
    assert_eq!(table.iter().len(), 1);

    // 两次失败都不应占用原本可用的 ID 或路径。
    let valid = Mount::builder()
        .id(rejected_id)
        .mount_point(other_point)
        .storage_id(original.storage_id())
        .build();
    table.register(valid)?;
    let ids: HashSet<_> = table.iter().map(Mount::id).collect();
    assert_eq!(ids, HashSet::from([id, rejected_id]));
    Ok(())
}

#[test]
fn longest_match_respects_whole_segments_in_either_registration_order() -> TestResult {
    let root = mount_at("/")?;
    let parent = mount_at("/媒体")?;
    let child = Mount::builder()
        .mount_point("/媒体/photos".parse()?)
        .storage_id(StorageInstanceId::new())
        .storage_path("public/images".parse()?)
        .build();
    let file = VirtualPath::try_from("/媒体/photos/旅行/a.jpg")?;

    for order in [[&root, &parent, &child], [&child, &parent, &root]] {
        let mut table = MountTable::new();
        for mount in order {
            table.register(mount.clone())?;
        }
        assert_eq!(table.get_at(&file), None);
        assert_eq!(table.find_mount(&file), Some(&child));
        assert_eq!(
            table.resolve(&file)?,
            Some((&child, "public/images/旅行/a.jpg".parse()?))
        );
        assert_eq!(
            table.resolve(child.mount_point())?,
            Some((&child, child.storage_path().clone()))
        );
        assert_eq!(
            table.find_mount(&"/媒体/photos-old".parse()?),
            Some(&parent)
        );
        assert_eq!(table.find_mount(&"/媒体库".parse()?), Some(&root));
        assert_eq!(table.find_mount(&VirtualPath::root()), Some(&root));
    }
    Ok(())
}

#[test]
fn removing_a_mount_preserves_descendants_and_releases_both_keys() -> TestResult {
    let mut table = MountTable::new();
    let parent = mount_at("/docs")?;
    let child = mount_at("/docs/private")?;
    let file = VirtualPath::try_from("/docs/private/a")?;
    assert_eq!(table.resolve(&file)?, None);
    let parent_id = table.register(parent.clone())?;
    let child_id = table.register(child.clone())?;

    assert_eq!(table.remove(parent_id), Some(parent.clone()));
    assert_eq!(table.remove(parent_id), None);
    assert_eq!(table.get(parent_id), None);
    assert_eq!(table.get_at(parent.mount_point()), None);
    assert_eq!(table.resolve(&"/docs/public".parse()?)?, None);
    assert_eq!(table.find_mount(&file), Some(&child));

    assert_eq!(table.register(parent.clone())?, parent_id);
    assert_eq!(table.remove(child_id), Some(child));
    assert_eq!(table.resolve(&file)?, Some((&parent, "private/a".parse()?)));
    Ok(())
}

#[test]
fn resolution_errors_do_not_fall_back_to_a_parent_mount() -> TestResult {
    let mut table = MountTable::new();
    let root = mount_at("/")?;
    table.register(root.clone())?;

    // 请求本身很短，只有子挂载的存储前缀会使结果超过长度上限。
    let prefix = "a/".repeat(MAX_PATH_BYTES / 2);
    let child = Mount::builder()
        .mount_point("/docs".parse()?)
        .storage_id(StorageInstanceId::new())
        .storage_path(prefix.trim_end_matches('/').parse()?)
        .build();
    let file = VirtualPath::try_from("/docs/a")?;
    assert_eq!(table.resolve(&file)?, Some((&root, "docs/a".parse()?)));
    table.register(child)?;
    assert_eq!(table.resolve(&file), Err(StoragePathError::TooLong));
    Ok(())
}
