use std::collections::HashMap;
use vfs_storage::StorageInstanceId;

// 验证不同实例可以独立登记，恢复已保存的 ID 后仍能找到原实例。
#[test]
fn restored_ids_identify_the_original_instances() -> Result<(), Box<dyn std::error::Error>> {
    let first = StorageInstanceId::new();
    let second = StorageInstanceId::new();
    let instances = HashMap::from([(first, "first"), (second, "second")]);

    let restored_first = first.to_string().parse::<StorageInstanceId>()?;
    let restored_second = StorageInstanceId::try_from(second.to_string())?;
    assert_eq!(instances.get(&restored_first), Some(&"first"));
    assert_eq!(instances.get(&restored_second), Some(&"second"));
    Ok(())
}

// 验证恢复时缺失的实例 ID 不会被自动替换为新 ID。
#[test]
fn restoring_an_empty_id_fails() {
    assert!("".parse::<StorageInstanceId>().is_err());
    assert!(StorageInstanceId::try_from("").is_err());
}
