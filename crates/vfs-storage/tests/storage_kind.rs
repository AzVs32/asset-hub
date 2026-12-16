use vfs_storage::{
    MAX_STORAGE_KIND_BYTES, StorageKind, StorageKindError, StorageKindRegistry,
    StorageKindRegistryError,
};

// 验证两个解析入口保留原始拼写，命名空间和名称都区分大小写。
#[test]
fn both_parsers_preserve_case_and_punctuation() -> Result<(), StorageKindError> {
    let text = "Org_2.storage-tools:Device.Sensor_1-x";
    let kind = StorageKind::try_from(text)?;
    assert_eq!(text.parse::<StorageKind>()?, kind);
    assert_eq!(kind.as_str(), text);
    assert_eq!(kind.namespace(), "Org_2.storage-tools");
    assert_eq!(kind.name(), "Device.Sensor_1-x");
    assert_eq!(kind.to_string(), text);
    let socket = StorageKind::try_from("linux:socket")?;
    assert_ne!(StorageKind::try_from("Linux:socket")?, socket);
    assert_ne!(StorageKind::try_from("linux:Socket")?, socket);
    Ok(())
}

// 验证 try_from 和 parse 对同一非法标识符返回相同的错误。
#[test]
fn invalid_kinds_report_the_same_error_through_both_parsers() {
    use StorageKindError::{Empty, InvalidFormat, InvalidName, InvalidNamespace};

    for (text, error) in [
        ("", Empty),
        ("linux.socket", InvalidFormat),
        (":socket", InvalidNamespace),
        (" linux:socket", InvalidNamespace),
        ("设备:sensor", InvalidNamespace),
        ("linux:", InvalidName),
        ("linux:socket:stream", InvalidName),
        ("linux:socket/stream", InvalidName),
        ("linux:socket ", InvalidName),
        ("device:传感器", InvalidName),
    ] {
        assert_eq!(StorageKind::try_from(text), Err(error), "{text:?}");
        assert_eq!(text.parse::<StorageKind>(), Err(error), "{text:?}");
    }
}

// 验证长度上限包含命名空间和冒号，恰好达到上限时通过，超出一个字节时失败。
#[test]
fn kind_limit_includes_the_namespace_and_separator() -> Result<(), StorageKindError> {
    let prefix = "device:";
    let exact = format!(
        "{prefix}{}",
        "a".repeat(MAX_STORAGE_KIND_BYTES - prefix.len())
    );
    let kind = StorageKind::try_from(exact.as_str())?;
    assert_eq!(kind.as_str(), exact);
    assert_eq!(exact.parse::<StorageKind>()?, kind);

    let over = format!("{exact}a");
    assert_eq!(
        StorageKind::try_from(over.as_str()),
        Err(StorageKindError::TooLong)
    );
    assert_eq!(over.parse::<StorageKind>(), Err(StorageKindError::TooLong));
    Ok(())
}

// 验证空构建器包含三种内置类型，没有额外的公共根类型。
#[test]
fn built_in_kinds_have_no_common_root() -> Result<(), Box<dyn std::error::Error>> {
    let registry = StorageKindRegistry::builder().build()?;
    for (kind, text) in [
        (StorageKind::file(), "core:file"),
        (StorageKind::directory(), "core:directory"),
        (StorageKind::symlink(), "core:symlink"),
    ] {
        assert_eq!(kind.as_str(), text);
        assert!(registry.contains(&StorageKind::try_from(text)?));
    }
    assert!(!registry.contains(&StorageKind::try_from("core:entry")?));
    Ok(())
}

// 验证注册只匹配完整标识符，不会隐式注册同名或带相同前缀的其他类型。
#[test]
fn driver_kinds_are_registered_independently() -> Result<(), Box<dyn std::error::Error>> {
    let mut builder = StorageKindRegistry::builder();
    let custom = ["linux:socket", "database:connection", "device:sensor"];
    for text in custom {
        builder.register(StorageKind::try_from(text)?);
    }
    let registry = builder.build()?;

    assert!(registry.contains(&StorageKind::file()));
    for text in custom {
        assert!(registry.contains(&StorageKind::try_from(text)?), "{text:?}");
    }
    for text in ["linux:socket.stream", "device:socket", "linux:Socket"] {
        assert!(
            !registry.contains(&StorageKind::try_from(text)?),
            "{text:?}"
        );
    }
    Ok(())
}

// 验证两种借用遍历都覆盖内置和自定义类型，且迭代器长度随消费递减，不依赖遍历顺序。
#[test]
fn borrowed_iterators_visit_each_kind_once() -> Result<(), Box<dyn std::error::Error>> {
    let mut builder = StorageKindRegistry::builder();
    builder.register(StorageKind::try_from("linux:socket")?);
    let registry = builder.build()?;
    let expected = [
        "core:directory",
        "core:file",
        "core:symlink",
        "linux:socket",
    ];

    let mut iter = registry.iter();
    let mut names = Vec::new();
    assert_eq!(iter.len(), expected.len());
    while let Some(kind) = iter.next() {
        names.push(kind.as_str());
        assert_eq!(iter.len(), expected.len() - names.len());
    }
    names.sort_unstable();
    assert_eq!(names, expected);

    let mut borrowed = Vec::new();
    for kind in &registry {
        borrowed.push(kind.as_str());
    }
    borrowed.sort_unstable();
    assert_eq!(borrowed, expected);
    Ok(())
}

// 验证构建时只保留完整的小写 core 命名空间，内置类型也不能重新声明。
#[test]
fn only_the_exact_core_namespace_is_reserved() -> Result<(), Box<dyn std::error::Error>> {
    for kind in [StorageKind::file(), StorageKind::try_from("core:custom")?] {
        let mut builder = StorageKindRegistry::builder();
        builder.register(kind.clone());
        assert_eq!(
            builder.build().err(),
            Some(StorageKindRegistryError::ReservedNamespace(kind))
        );
    }

    let mut builder = StorageKindRegistry::builder();
    let extension = StorageKind::try_from("core.ext:socket")?;
    let uppercase = StorageKind::try_from("CORE:socket")?;
    builder.register(extension.clone());
    builder.register(uppercase.clone());
    let registry = builder.build()?;
    assert!(registry.contains(&extension));
    assert!(registry.contains(&uppercase));
    Ok(())
}

// 验证重复声明在构建时被拒绝，错误保留冲突的标识符。
#[test]
fn duplicate_declarations_report_the_conflicting_kind() -> Result<(), StorageKindError> {
    let mut builder = StorageKindRegistry::builder();
    let socket = StorageKind::try_from("linux:socket")?;
    builder.register(socket.clone());
    builder.register(StorageKind::try_from("device:sensor")?);
    builder.register("linux:socket".parse()?);
    assert_eq!(
        builder.build().err(),
        Some(StorageKindRegistryError::Duplicate(socket))
    );
    Ok(())
}
