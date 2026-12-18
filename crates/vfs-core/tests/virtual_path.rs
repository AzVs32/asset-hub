use std::collections::HashMap;
use vfs_core::{VirtualPath, VirtualPathError};
use vfs_storage::{
    MAX_PATH_BYTES, MAX_PATH_SEGMENT_BYTES, PathSegment, PathSegmentError, StoragePath,
};

#[test]
fn root_has_no_name_or_parent_and_joins_with_one_slash() -> Result<(), VirtualPathError> {
    let root = VirtualPath::root();
    assert_eq!("/".parse::<VirtualPath>()?, root);
    assert!(root.is_root());
    assert_eq!(root.segments().next(), None);
    assert_eq!(root.last_name(), None);
    assert_eq!(root.parent(), None);

    let child = root.join(&PathSegment::try_from("docs")?)?;
    assert_eq!(child.as_str(), "/docs");
    assert!(!child.is_root());
    assert_eq!(child.last_name(), Some("docs"));
    assert_eq!(child.parent(), Some(root));
    Ok(())
}

#[test]
fn ancestors_include_self_and_end_at_the_root_once() -> Result<(), VirtualPathError> {
    let root = VirtualPath::root();
    assert!(root.ancestor_strs().eq(["/"]));

    let path = VirtualPath::try_from("/资料/旅行/海边.jpg")?;
    let expected = ["/资料/旅行/海边.jpg", "/资料/旅行", "/资料", "/"];
    assert!(path.ancestor_strs().eq(expected));

    // 借用的祖先路径应与逐级获取的独立父路径一致。
    let mut current = Some(path.clone());
    for ancestor in path.ancestor_strs() {
        assert_eq!(current.as_ref().map(VirtualPath::as_str), Some(ancestor));
        current = current.and_then(|p| p.parent());
    }
    assert_eq!(current, None);
    Ok(())
}

#[test]
fn borrowed_keys_match_only_the_original_path_spelling() -> Result<(), VirtualPathError> {
    let paths = HashMap::from([
        (VirtualPath::root(), 0),
        (VirtualPath::try_from("/Docs/资料")?, 1),
    ]);
    assert_eq!(paths.get("/"), Some(&0));
    assert_eq!(paths.get("/Docs/资料"), Some(&1));
    assert_eq!(paths.get("/docs/资料"), None);
    assert_eq!(paths.get("/Docs/资料/"), None);
    Ok(())
}

#[test]
fn paths_preserve_segment_spelling_and_order() -> Result<(), VirtualPathError> {
    let text = r"/资料/.hidden/12:30\report";
    let path = VirtualPath::try_from(text)?;
    assert_eq!(VirtualPath::try_from(text.to_owned())?, path);
    assert_eq!(path.to_string(), text);
    let mut segments = path.segments();
    assert_eq!(segments.next_back(), Some(r"12:30\report"));
    assert_eq!(segments.next(), Some("资料"));
    assert_eq!(segments.next(), Some(".hidden"));
    assert_eq!(segments.next(), None);

    let parent = VirtualPath::try_from("/资料/.hidden")?;
    assert_eq!(parent.join(&PathSegment::try_from(r"12:30\report")?)?, path);
    assert_eq!(path.last_name(), Some(r"12:30\report"));
    assert_eq!(path.parent(), Some(parent));
    Ok(())
}

#[test]
fn all_parsers_reject_relative_paths_and_invalid_segments_without_normalizing() {
    use VirtualPathError::{InvalidSegment, RelativePath};

    for (text, error) in [
        ("", RelativePath),
        ("docs/file", RelativePath),
        (r"C:\logs", RelativePath),
        ("//", InvalidSegment(PathSegmentError::Empty)),
        ("//docs", InvalidSegment(PathSegmentError::Empty)),
        ("/docs//file", InvalidSegment(PathSegmentError::Empty)),
        ("/docs/", InvalidSegment(PathSegmentError::Empty)),
        ("/./a", InvalidSegment(PathSegmentError::ReservedName)),
        ("/a/..", InvalidSegment(PathSegmentError::ReservedName)),
        (
            "/a/b\0c",
            InvalidSegment(PathSegmentError::ForbiddenChar('\0')),
        ),
    ] {
        assert_eq!(VirtualPath::try_from(text), Err(error), "{text:?}");
        assert_eq!(
            VirtualPath::try_from(text.to_owned()),
            Err(error),
            "{text:?}"
        );
        assert_eq!(text.parse::<VirtualPath>(), Err(error), "{text:?}");
    }
}

#[test]
fn prefix_matches_whole_segments_and_yields_a_storage_path()
-> Result<(), Box<dyn std::error::Error>> {
    let root = VirtualPath::root();
    let docs = VirtualPath::try_from("/docs")?;
    let file = VirtualPath::try_from("/docs/文档/report")?;
    assert_eq!(root.strip_prefix(&root), Some(""));
    assert_eq!(file.strip_prefix(&root), Some("docs/文档/report"));
    assert_eq!(docs.strip_prefix(&docs), Some(""));
    assert_eq!(docs.strip_prefix(&file), None);
    assert_eq!(
        VirtualPath::try_from("/docs-old")?.strip_prefix(&docs),
        None
    );

    let suffix = file.strip_prefix(&docs).ok_or("missing relative path")?;
    assert_eq!(StoragePath::try_from(suffix)?.as_str(), "文档/report");
    Ok(())
}

#[test]
fn segment_limit_applies_independently_of_total_length() -> Result<(), VirtualPathError> {
    let name = format!("{}图", "a".repeat(MAX_PATH_SEGMENT_BYTES - "图".len()));
    let path = format!("/dir/{name}");
    assert_eq!(
        path.parse::<VirtualPath>()?.last_name(),
        Some(name.as_str())
    );
    assert_eq!(
        format!("{path}x").parse::<VirtualPath>(),
        Err(VirtualPathError::InvalidSegment(PathSegmentError::TooLong))
    );
    Ok(())
}

#[test]
fn parsing_and_joining_count_the_leading_slash_and_utf8_bytes() -> Result<(), VirtualPathError> {
    let prefix = "/a".repeat((MAX_PATH_BYTES - "/图".len()) / 2);
    let parent = VirtualPath::try_from(prefix.as_str())?;
    let exact = format!("{prefix}/图");
    assert_eq!(exact.len(), MAX_PATH_BYTES);
    assert_eq!(parent.join(&PathSegment::try_from("图")?)?, exact.parse()?);
    assert_eq!(
        VirtualPath::try_from(format!("{exact}x")),
        Err(VirtualPathError::TooLong)
    );
    assert_eq!(
        parent.join(&PathSegment::try_from("图x")?),
        Err(VirtualPathError::TooLong)
    );
    Ok(())
}
