use vfs_entry::{
    EntryType, EntryTypeError, EntryTypeRegistry, EntryTypeRegistryError, MAX_ENTRY_TYPE_BYTES,
};
use vfs_storage::{StorageKind, StorageKindRegistry};

// 验证两个解析入口保留大小写和标点，只有冒号分隔命名空间与名称。
#[test]
fn both_parsers_preserve_identifier_parts() -> Result<(), EntryTypeError> {
    let text = "Org_2.media-tools:Image.PNG_1-x";
    let id = EntryType::try_from(text)?;
    assert_eq!(text.parse::<EntryType>()?, id);
    assert_eq!(id.as_str(), text);
    assert_eq!(id.namespace(), "Org_2.media-tools");
    assert_eq!(id.name(), "Image.PNG_1-x");
    assert_eq!(id.to_string(), text);
    assert_ne!(text.to_ascii_lowercase().parse::<EntryType>()?, id);
    Ok(())
}

// 验证两个解析入口对格式、命名空间和名称错误的分类一致。
#[test]
fn invalid_identifiers_report_the_same_error_through_both_parsers() {
    use EntryTypeError::{Empty, InvalidFormat, InvalidName, InvalidNamespace};

    for (text, error) in [
        ("", Empty),
        ("media.image", InvalidFormat),
        (":image", InvalidNamespace),
        (" media:image", InvalidNamespace),
        ("媒体:image", InvalidNamespace),
        ("media:", InvalidName),
        ("media:image:png", InvalidName),
        ("media:image/png", InvalidName),
        ("media:image ", InvalidName),
        ("media:图片", InvalidName),
    ] {
        assert_eq!(EntryType::try_from(text), Err(error.clone()), "{text:?}");
        assert_eq!(text.parse::<EntryType>(), Err(error), "{text:?}");
    }
}

// 验证长度上限包含命名空间、冒号和名称，超出一个字节时拒绝。
#[test]
fn identifier_limit_includes_the_namespace_and_separator() -> Result<(), EntryTypeError> {
    let prefix = "media:";
    let exact = format!(
        "{prefix}{}",
        "a".repeat(MAX_ENTRY_TYPE_BYTES - prefix.len())
    );
    let id = EntryType::try_from(exact.as_str())?;
    assert_eq!(id.as_str(), exact);
    assert_eq!(exact.parse::<EntryType>()?, id);

    let over = format!("{exact}b");
    assert_eq!(
        EntryType::try_from(over.as_str()),
        Err(EntryTypeError::TooLong)
    );
    assert_eq!(over.parse::<EntryType>(), Err(EntryTypeError::TooLong));
    Ok(())
}

// 验证内置存储类型各自成为独立的根，根之间没有继承关系。
#[test]
fn built_in_kinds_form_independent_roots() -> Result<(), Box<dyn std::error::Error>> {
    let kinds = StorageKindRegistry::builder().build()?;
    let registry = EntryTypeRegistry::builder().build(&kinds)?;
    for (root, kind) in [
        (EntryType::file(), StorageKind::file()),
        (EntryType::directory(), StorageKind::directory()),
        (EntryType::symlink(), StorageKind::symlink()),
    ] {
        assert_eq!(root, EntryType::from(&kind));
        assert!(registry.contains(&root));
        assert!(registry.is_root(&root)?);
        assert_eq!(registry.parent(&root)?, None);
        assert_eq!(registry.storage_kind(&root)?, &kind);
        for other in &kinds {
            assert_eq!(
                registry.is_a(&root, &EntryType::from(other))?,
                &kind == other
            );
        }
    }
    assert!(!registry.contains(&EntryType::try_from("core:entry")?));
    Ok(())
}

// 验证两种转换都保留原始标识符，只有传入构建器的存储类型才会成为根。
#[test]
fn driver_roots_come_from_the_supplied_registry() -> Result<(), Box<dyn std::error::Error>> {
    let kind = StorageKind::try_from("Driver.db:Connection.v2")?;
    let root = EntryType::from(&kind);
    assert_eq!(root, EntryType::from(kind.clone()));
    assert_eq!(root.as_str(), kind.as_str());
    assert_eq!(root.namespace(), kind.namespace());
    assert_eq!(root.name(), kind.name());

    let built_ins = StorageKindRegistry::builder().build()?;
    let original = EntryTypeRegistry::builder().build(&built_ins)?;
    let mut kinds = StorageKindRegistry::builder();
    kinds.register(kind.clone());
    let registry = EntryTypeRegistry::builder().build(&kinds.build()?)?;
    assert!(!original.contains(&root));
    assert!(registry.is_root(&root)?);
    assert_eq!(registry.parent(&root)?, None);
    assert_eq!(registry.storage_kind(&root)?, &kind);
    Ok(())
}

// 验证逆序声明的多层子类型保留直接父节点，并继承自定义根的存储类型。
#[test]
fn descendants_resolve_to_their_driver_root() -> Result<(), Box<dyn std::error::Error>> {
    let database = StorageKind::try_from("database:connection")?;
    let mut kinds = StorageKindRegistry::builder();
    kinds.register(database.clone());
    let kinds = kinds.build()?;
    let root = EntryType::from(&database);
    let sql = EntryType::try_from("database:sql")?;
    let sqlite = EntryType::try_from("engine:sqlite")?;
    let mysql = EntryType::try_from("engine:mysql")?;
    let image = EntryType::try_from("media:image")?;

    let mut builder = EntryTypeRegistry::builder();
    builder.register(sqlite.clone(), sql.clone());
    builder.register(mysql.clone(), sql.clone());
    builder.register(sql.clone(), root.clone());
    builder.register(image.clone(), EntryType::file());
    let registry = builder.build(&kinds)?;

    assert_eq!(registry.parent(&sql)?, Some(&root));
    for child in [&sqlite, &mysql] {
        assert!(!registry.is_root(child)?);
        assert_eq!(registry.parent(child)?, Some(&sql));
        assert_eq!(registry.storage_kind(child)?, &database);
        assert!(registry.is_a(child, child)?);
        assert!(registry.is_a(child, &sql)?);
        assert!(registry.is_a(child, &root)?);
        assert!(!registry.is_a(&sql, child)?);
    }
    assert!(!registry.is_a(&sqlite, &mysql)?);
    assert_eq!(registry.storage_kind(&image)?, &StorageKind::file());
    assert!(!registry.is_a(&sqlite, &image)?);
    assert!(!registry.is_a(&image, &root)?);
    Ok(())
}

// 验证未知类型与无父节点、跨树查询的结果不同，即使两个未知标识符相同也要报错。
#[test]
fn queries_reject_unknown_types_in_either_position() -> Result<(), Box<dyn std::error::Error>> {
    let kinds = StorageKindRegistry::builder().build()?;
    let registry = EntryTypeRegistry::builder().build(&kinds)?;
    let unknown = EntryType::try_from("media:image")?;
    let file = EntryType::file();
    let error = EntryTypeRegistryError::UnknownType(unknown.clone());
    assert!(!registry.contains(&unknown));
    assert_eq!(registry.is_root(&unknown), Err(error.clone()));
    assert_eq!(registry.parent(&unknown), Err(error.clone()));
    assert_eq!(registry.storage_kind(&unknown), Err(error.clone()));
    assert_eq!(registry.is_a(&unknown, &file), Err(error.clone()));
    assert_eq!(registry.is_a(&file, &unknown), Err(error.clone()));
    assert_eq!(registry.is_a(&unknown, &unknown), Err(error));
    Ok(())
}

// 验证内置根和驱动根均不能重新声明，根冲突优先于保留命名空间错误。
#[test]
fn child_declarations_cannot_redefine_roots() -> Result<(), Box<dyn std::error::Error>> {
    let mut kinds = StorageKindRegistry::builder();
    kinds.register(StorageKind::try_from("linux:socket")?);
    let kinds = kinds.build()?;
    for kind in &kinds {
        let root = EntryType::from(kind);
        let mut builder = EntryTypeRegistry::builder();
        builder.register(root.clone(), EntryType::file());
        assert_eq!(
            builder.build(&kinds).err(),
            Some(EntryTypeRegistryError::RootConflict(root))
        );
    }
    Ok(())
}

// 验证只有完整的 core 命名空间被保留，允许带相同前缀的其他命名空间。
#[test]
fn only_the_exact_core_namespace_is_reserved() -> Result<(), Box<dyn std::error::Error>> {
    let kinds = StorageKindRegistry::builder().build()?;
    let reserved = EntryType::try_from("core:custom")?;
    let mut builder = EntryTypeRegistry::builder();
    builder.register(reserved.clone(), EntryType::file());
    assert_eq!(
        builder.build(&kinds).err(),
        Some(EntryTypeRegistryError::ReservedNamespace(reserved))
    );

    let id = EntryType::try_from("core.ext:image")?;
    let mut builder = EntryTypeRegistry::builder();
    builder.register(id.clone(), EntryType::file());
    assert!(builder.build(&kinds)?.contains(&id));
    Ok(())
}

// 验证同一标识符在同一棵树内或跨树重复声明都会失败。
#[test]
fn duplicate_identifiers_are_rejected_across_trees() -> Result<(), Box<dyn std::error::Error>> {
    let kinds = StorageKindRegistry::builder().build()?;
    let id = EntryType::try_from("media:image")?;
    for parent in [EntryType::file(), EntryType::directory()] {
        let mut builder = EntryTypeRegistry::builder();
        builder.register(id.clone(), EntryType::file());
        builder.register(id.clone(), parent);
        assert_eq!(
            builder.build(&kinds).err(),
            Some(EntryTypeRegistryError::Duplicate(id.clone()))
        );
    }
    Ok(())
}

// 验证链中缺失的父类型会定位到直接引用它的节点，转换后的未注册存储类型也不例外。
#[test]
fn missing_driver_root_reports_the_direct_child() -> Result<(), Box<dyn std::error::Error>> {
    let kinds = StorageKindRegistry::builder().build()?;
    let parent = EntryType::from(StorageKind::try_from("database:connection")?);
    let id = EntryType::try_from("database:sql")?;
    let mut builder = EntryTypeRegistry::builder();
    builder.register(EntryType::try_from("engine:sqlite")?, id.clone());
    builder.register(id.clone(), parent.clone());
    assert_eq!(
        builder.build(&kinds).err(),
        Some(EntryTypeRegistryError::UnknownParent { id, parent })
    );
    Ok(())
}

// 验证类型不能直接继承自身。
#[test]
fn a_type_cannot_be_its_own_parent() -> Result<(), Box<dyn std::error::Error>> {
    let kinds = StorageKindRegistry::builder().build()?;
    let id = EntryType::try_from("media:image")?;
    let mut builder = EntryTypeRegistry::builder();
    builder.register(id.clone(), id.clone());
    assert_eq!(
        builder.build(&kinds).err(),
        Some(EntryTypeRegistryError::InheritanceCycle(id))
    );
    Ok(())
}

// 验证间接循环报告环内节点，不受遍历起点影响。
#[test]
fn indirect_cycles_report_a_member_of_the_cycle() -> Result<(), Box<dyn std::error::Error>> {
    let kinds = StorageKindRegistry::builder().build()?;
    let a = EntryType::try_from("test:a")?;
    let b = EntryType::try_from("test:b")?;
    let c = EntryType::try_from("test:c")?;
    let mut builder = EntryTypeRegistry::builder();
    builder.register(EntryType::try_from("test:child")?, a.clone());
    builder.register(a.clone(), b.clone());
    builder.register(b.clone(), c.clone());
    builder.register(c.clone(), a.clone());
    assert!(matches!(
        builder.build(&kinds),
        Err(EntryTypeRegistryError::InheritanceCycle(id)) if id == a || id == b || id == c
    ));
    Ok(())
}
