use vfs_storage::{
    EntryName, EntryNameError, MAX_ENTRY_NAME_BYTES, MAX_PATH_BYTES, StoragePath, StoragePathError,
};

// 验证 try_from 和 parse 对同一非法名称返回相同的错误。
#[test]
fn invalid_names_report_the_same_error_through_both_parsers() {
    for (text, error) in [
        ("", EntryNameError::Empty),
        (".", EntryNameError::ReservedName),
        ("..", EntryNameError::ReservedName),
        ("a/b", EntryNameError::Separator),
        ("a\\b", EntryNameError::ForbiddenChar('\\')),
        ("a:b", EntryNameError::ForbiddenChar(':')),
        ("a\0b", EntryNameError::ForbiddenChar('\0')),
    ] {
        assert_eq!(EntryName::try_from(text), Err(error), "{text:?}");
        assert_eq!(text.parse::<EntryName>(), Err(error), "{text:?}");
    }
}

// 验证单个名称的长度按 UTF-8 字节计算，即使整条路径未超长也要拒绝超长名称。
#[test]
fn name_limit_counts_utf8_bytes_per_component() -> Result<(), EntryNameError> {
    let name = format!("{}图", "a".repeat(MAX_ENTRY_NAME_BYTES - "图".len()));
    assert_eq!(EntryName::try_from(name.as_str())?.as_str(), name);

    let over = format!("{name}a");
    assert_eq!(over.parse::<EntryName>(), Err(EntryNameError::TooLong));
    assert_eq!(
        format!("dir/{over}").parse::<StoragePath>(),
        Err(StoragePathError::InvalidComponent(EntryNameError::TooLong))
    );
    Ok(())
}

// 验证根路径没有分量和父路径，且单层路径的父路径就是根路径。
#[test]
fn root_has_no_components_and_is_the_parent_of_a_single_name() -> Result<(), StoragePathError> {
    let root = StoragePath::root();
    assert_eq!(StoragePath::try_from("")?, root);
    assert!(root.is_root());
    assert_eq!(root.as_str(), "");
    assert_eq!(root.components().next(), None);
    assert_eq!(root.parent(), None);
    assert_eq!(root.last_name(), None);

    let child = root.join(&EntryName::try_from(".hidden")?)?;
    assert!(!child.is_root());
    assert_eq!(child.as_str(), ".hidden");
    assert_eq!(child.last_name(), Some(".hidden"));
    assert_eq!(child.parent(), Some(root));
    Ok(())
}

// 验证从两端交替遍历嵌套路径时，每个分量都完整返回且只出现一次。
#[test]
fn nested_components_can_be_read_from_both_ends() -> Result<(), StoragePathError> {
    let path: StoragePath = "images/旅行/photo.png".parse()?;
    let mut parts = path.components();
    assert_eq!(parts.next_back(), Some("photo.png"));
    assert_eq!(parts.next(), Some("images"));
    assert_eq!(parts.next(), Some("旅行"));
    assert_eq!(parts.next_back(), None);
    assert_eq!(path.last_name(), Some("photo.png"));
    assert_eq!(path.parent(), Some(StoragePath::try_from("images/旅行")?));
    Ok(())
}

// 验证父路径与末级名称重新拼接后，结果与原路径一致。
#[test]
fn joining_parent_and_last_name_restores_the_path() -> Result<(), Box<dyn std::error::Error>> {
    for text in [".hidden", "docs/readme.txt", "images/旅行/照片.png"] {
        let path = StoragePath::try_from(text)?;
        let parent = path.parent().ok_or("missing parent")?;
        let name = EntryName::try_from(path.last_name().ok_or("missing last name")?)?;
        assert_eq!(parent.join(&name)?, path);
    }
    Ok(())
}

// 验证解析器直接拒绝绝对路径和含非法分量的路径，不自动修正输入。
#[test]
fn paths_reject_absolute_and_invalid_components_without_normalizing() {
    use StoragePathError::{AbsolutePath, InvalidComponent};

    for (text, error) in [
        ("/", AbsolutePath),
        ("/a", AbsolutePath),
        ("a/", InvalidComponent(EntryNameError::Empty)),
        ("a//b", InvalidComponent(EntryNameError::Empty)),
        ("a/./b", InvalidComponent(EntryNameError::ReservedName)),
        ("a/..", InvalidComponent(EntryNameError::ReservedName)),
        (
            "a/b:c",
            InvalidComponent(EntryNameError::ForbiddenChar(':')),
        ),
    ] {
        assert_eq!(StoragePath::try_from(text), Err(error), "{text:?}");
        assert_eq!(text.parse::<StoragePath>(), Err(error), "{text:?}");
    }
}

// 验证解析和拼接都将分隔符计入总长度，路径恰好达到上限时通过，超出一个字节时失败。
#[test]
fn parsing_and_joining_count_separators_toward_the_path_limit() -> Result<(), StoragePathError> {
    let prefix = "a/".repeat((MAX_PATH_BYTES - "é".len()) / 2);
    let parent = StoragePath::try_from(prefix.trim_end_matches('/'))?;
    let exact = format!("{prefix}é");
    assert_eq!(exact.len(), MAX_PATH_BYTES);
    assert_eq!(
        parent.join(&EntryName::try_from("é")?)?,
        StoragePath::try_from(exact.as_str())?
    );

    let over = format!("{exact}a");
    assert_eq!(over.parse::<StoragePath>(), Err(StoragePathError::TooLong));
    assert_eq!(
        parent.join(&EntryName::try_from("éa")?),
        Err(StoragePathError::TooLong)
    );
    Ok(())
}
