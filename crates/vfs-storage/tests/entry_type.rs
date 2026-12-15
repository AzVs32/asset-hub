use vfs_storage::{
    EntryType, EntryTypeError, EntryTypeRegistry, EntryTypeRegistryError, MAX_ENTRY_TYPE_BYTES,
};

// 验证两个解析入口保留原始拼写，大小写不同的标识符互不相等。
#[test]
fn both_parsers_preserve_case_and_allowed_punctuation() -> Result<(), EntryTypeError> {
    let text = "Org_2.media-tools:Image.PNG_1-x";
    let id = EntryType::try_from(text)?;
    assert_eq!(id.as_str(), text);
    assert_eq!(id.to_string(), text);
    assert_eq!(text.parse::<EntryType>()?, id);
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

// 验证空构建器自动加入内置类型，只有根类型没有父类型。
#[test]
fn built_in_types_share_a_single_root() -> Result<(), EntryTypeRegistryError> {
    let registry = EntryTypeRegistry::builder().build()?;
    let root = EntryType::entry();
    assert_eq!(root.as_str(), "core:entry");
    assert!(registry.contains(&root));
    assert_eq!(registry.parent(&root)?, None);
    assert!(registry.is_a(&root, &root)?);

    for (id, text) in [
        (EntryType::file(), "core:file"),
        (EntryType::directory(), "core:directory"),
        (EntryType::symlink(), "core:symlink"),
    ] {
        assert_eq!(id.as_str(), text);
        assert!(registry.contains(&id));
        assert_eq!(registry.parent(&id)?, Some(&root));
        assert!(registry.is_a(&id, &root)?);
        assert!(!registry.is_a(&root, &id)?);
    }
    Ok(())
}

// 验证先注册子类型也能解析继承链，且兄弟类型互不继承。
#[test]
fn children_can_be_registered_before_their_parent() -> Result<(), Box<dyn std::error::Error>> {
    let image = EntryType::try_from("media:image")?;
    let png = EntryType::try_from("media:png")?;
    let jpeg = EntryType::try_from("media:jpeg")?;
    let mut builder = EntryTypeRegistry::builder();
    builder.register(png.clone(), image.clone());
    builder.register(jpeg.clone(), image.clone());
    builder.register(image.clone(), EntryType::file());
    let registry = builder.build()?;

    assert_eq!(registry.parent(&png)?, Some(&image));
    assert!(registry.is_a(&png, &png)?);
    assert!(registry.is_a(&png, &image)?);
    assert!(registry.is_a(&png, &EntryType::file())?);
    assert!(registry.is_a(&jpeg, &EntryType::entry())?);
    assert!(!registry.is_a(&image, &png)?);
    assert!(!registry.is_a(&png, &jpeg)?);
    assert!(!registry.is_a(&png, &EntryType::directory())?);
    Ok(())
}

// 验证合法的标识符不一定已注册，查询未知类型时不能误判为根类型或返回布尔值。
#[test]
fn queries_reject_unknown_types_in_either_position() -> Result<(), Box<dyn std::error::Error>> {
    let registry = EntryTypeRegistry::builder().build()?;
    let unknown = EntryType::try_from("media:image")?;
    let file = EntryType::file();
    let error = EntryTypeRegistryError::UnknownType(unknown.clone());
    assert!(!registry.contains(&unknown));
    assert_eq!(registry.parent(&unknown), Err(error.clone()));
    assert_eq!(registry.is_a(&unknown, &file), Err(error.clone()));
    assert_eq!(registry.is_a(&file, &unknown), Err(error.clone()));
    assert_eq!(registry.is_a(&unknown, &unknown), Err(error));
    Ok(())
}

// 验证保留规则匹配完整命名空间，允许以 core 开头的其他命名空间。
#[test]
fn only_the_exact_core_namespace_is_reserved() -> Result<(), Box<dyn std::error::Error>> {
    for id in [EntryType::file(), EntryType::try_from("core:custom")?] {
        let mut builder = EntryTypeRegistry::builder();
        builder.register(id.clone(), EntryType::entry());
        assert_eq!(
            builder.build().err(),
            Some(EntryTypeRegistryError::ReservedNamespace(id))
        );
    }

    let id = EntryType::try_from("core.ext:image")?;
    let mut builder = EntryTypeRegistry::builder();
    builder.register(id.clone(), EntryType::file());
    assert!(builder.build()?.contains(&id));
    Ok(())
}

// 验证重复注册同一类型时，无论父类型是否相同都报错。
#[test]
fn duplicate_identifiers_are_rejected_even_with_the_same_parent() -> Result<(), EntryTypeError> {
    let id = EntryType::try_from("media:image")?;
    for parent in [EntryType::file(), EntryType::directory()] {
        let mut builder = EntryTypeRegistry::builder();
        builder.register(id.clone(), EntryType::file());
        builder.register(id.clone(), parent);
        assert_eq!(
            builder.build().err(),
            Some(EntryTypeRegistryError::Duplicate(id.clone()))
        );
    }
    Ok(())
}

// 验证缺失父类型的错误同时指出子类型和未注册的父类型。
#[test]
fn missing_parent_reports_both_identifiers() -> Result<(), EntryTypeError> {
    let id = EntryType::try_from("media:png")?;
    let parent = EntryType::try_from("media:image")?;
    let mut builder = EntryTypeRegistry::builder();
    builder.register(id.clone(), parent.clone());
    assert_eq!(
        builder.build().err(),
        Some(EntryTypeRegistryError::UnknownParent { id, parent })
    );
    Ok(())
}

// 验证直接继承自身时，构建失败并指出该类型。
#[test]
fn a_type_cannot_be_its_own_parent() -> Result<(), EntryTypeError> {
    let id = EntryType::try_from("media:image")?;
    let mut builder = EntryTypeRegistry::builder();
    builder.register(id.clone(), id.clone());
    assert_eq!(
        builder.build().err(),
        Some(EntryTypeRegistryError::InheritanceCycle(id))
    );
    Ok(())
}

// 遍历起点不固定，报错的类型必须在环内，不能是指向环的子类型。
#[test]
fn indirect_cycles_report_a_member_of_the_cycle() -> Result<(), EntryTypeError> {
    let a = EntryType::try_from("test:a")?;
    let b = EntryType::try_from("test:b")?;
    let c = EntryType::try_from("test:c")?;
    let mut builder = EntryTypeRegistry::builder();
    builder.register(EntryType::try_from("test:child")?, a.clone());
    builder.register(a.clone(), b.clone());
    builder.register(b.clone(), c.clone());
    builder.register(c.clone(), a.clone());
    assert!(matches!(
        builder.build(),
        Err(EntryTypeRegistryError::InheritanceCycle(id)) if id == a || id == b || id == c
    ));
    Ok(())
}
