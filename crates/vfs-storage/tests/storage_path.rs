use vfs_storage::{
    MAX_PATH_BYTES, MAX_PATH_SEGMENT_BYTES, PathSegment, PathSegmentError, StoragePath,
    StoragePathError,
};

// 验证路径总长度未超限时，仍会拒绝过长的单个路径段。
#[test]
fn a_short_path_still_rejects_an_oversized_segment() {
    let path = format!("dir/{}", "a".repeat(MAX_PATH_SEGMENT_BYTES + 1));
    assert!(path.len() < MAX_PATH_BYTES);
    assert_eq!(
        path.parse::<StoragePath>(),
        Err(StoragePathError::InvalidSegment(PathSegmentError::TooLong))
    );
}

// 验证根路径不含路径段，也没有父路径，且单层路径的父路径就是根路径。
#[test]
fn root_has_no_segments_and_is_the_parent_of_a_single_name() -> Result<(), StoragePathError> {
    let root = StoragePath::root();
    assert_eq!(StoragePath::try_from("")?, root);
    assert!(root.is_root());
    assert_eq!(root.as_str(), "");
    assert_eq!(root.segments().next(), None);
    assert_eq!(root.parent(), None);
    assert_eq!(root.last_name(), None);

    let child = StoragePath::try_from(".hidden")?;
    assert!(!child.is_root());
    assert_eq!(child.as_str(), ".hidden");
    assert_eq!(child.last_name(), Some(".hidden"));
    assert_eq!(child.parent(), Some(root));
    Ok(())
}

#[test]
fn joining_the_root_on_either_side_preserves_the_path() -> Result<(), StoragePathError> {
    let root = StoragePath::root();
    let path = StoragePath::try_from("images/旅行")?;
    assert_eq!(root.join(&root)?, root);
    assert_eq!(root.join(&path)?, path);
    assert_eq!(path.join(&root)?, path);
    Ok(())
}

#[test]
fn join_appends_all_segments_in_order() -> Result<(), StoragePathError> {
    let base = StoragePath::try_from("public/images")?;
    let suffix = StoragePath::try_from("旅行/2026/照片.png")?;
    let joined = base.join(&suffix)?;
    assert_eq!(joined.as_str(), "public/images/旅行/2026/照片.png");
    assert!(
        joined
            .segments()
            .eq(base.segments().chain(suffix.segments()))
    );
    Ok(())
}

// 验证从两端交替遍历嵌套路径时，每个路径段都完整返回且只出现一次。
#[test]
fn nested_segments_can_be_read_from_both_ends() -> Result<(), StoragePathError> {
    let path: StoragePath = "images/旅行/photo.png".parse()?;
    let mut parts = path.segments();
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
        let name = PathSegment::try_from(path.last_name().ok_or("missing last name")?)?;
        assert_eq!(parent.join(&StoragePath::from(name))?, path);
    }
    Ok(())
}

#[test]
fn only_forward_slashes_separate_segments() -> Result<(), StoragePathError> {
    let path: StoragePath = r"logs/12:30\report".parse()?;
    let name = StoragePath::try_from(r"12:30\report")?;
    assert!(path.segments().eq(["logs", name.as_str()]));
    assert_eq!(StoragePath::try_from("logs")?.join(&name)?, path);
    Ok(())
}

// 验证解析器直接拒绝绝对路径和含非法路径段的路径，不自动修正输入。
#[test]
fn paths_reject_absolute_and_invalid_segments_without_normalizing() {
    use StoragePathError::{AbsolutePath, InvalidSegment};

    for (text, error) in [
        ("/", AbsolutePath),
        ("/a", AbsolutePath),
        ("a/", InvalidSegment(PathSegmentError::Empty)),
        ("a//b", InvalidSegment(PathSegmentError::Empty)),
        ("a/./b", InvalidSegment(PathSegmentError::ReservedName)),
        ("a/..", InvalidSegment(PathSegmentError::ReservedName)),
        (
            "a/b\0c",
            InvalidSegment(PathSegmentError::ForbiddenChar('\0')),
        ),
    ] {
        assert_eq!(StoragePath::try_from(text), Err(error), "{text:?}");
        assert_eq!(text.parse::<StoragePath>(), Err(error), "{text:?}");
    }
}

// 验证解析和拼接都将分隔符计入总长度，路径恰好达到上限时通过，超出一个字节时失败。
#[test]
fn parsing_and_joining_count_separators_toward_the_path_limit() -> Result<(), StoragePathError> {
    let suffix = StoragePath::try_from("b/é")?;
    let prefix = "a/".repeat((MAX_PATH_BYTES - suffix.as_str().len()) / 2);
    let parent = StoragePath::try_from(prefix.trim_end_matches('/'))?;
    let exact = format!("{prefix}{suffix}");
    assert_eq!(exact.len(), MAX_PATH_BYTES);
    let full = StoragePath::try_from(exact.as_str())?;
    assert_eq!(parent.join(&suffix)?, full);
    assert_eq!(full.join(&StoragePath::root())?, full);
    assert_eq!(StoragePath::root().join(&full)?, full);

    let over = format!("{exact}a");
    assert_eq!(over.parse::<StoragePath>(), Err(StoragePathError::TooLong));
    assert_eq!(
        parent.join(&StoragePath::try_from("b/éa")?),
        Err(StoragePathError::TooLong)
    );
    Ok(())
}
