use vfs_storage::{MAX_PATH_SEGMENT_BYTES, PathSegment, PathSegmentError};

// 验证单段校验和两个解析入口对非法路径段返回相同的错误。
#[test]
fn invalid_segments_report_the_same_error_through_validation_and_parsing() {
    for (text, error) in [
        ("", PathSegmentError::Empty),
        (".", PathSegmentError::ReservedName),
        ("..", PathSegmentError::ReservedName),
        ("/a", PathSegmentError::ForbiddenChar('/')),
        ("a/b", PathSegmentError::ForbiddenChar('/')),
        ("a/", PathSegmentError::ForbiddenChar('/')),
        ("a\0b", PathSegmentError::ForbiddenChar('\0')),
        ("\0/", PathSegmentError::ForbiddenChar('\0')),
        ("/\0", PathSegmentError::ForbiddenChar('/')),
    ] {
        assert_eq!(PathSegment::validate(text), Err(error), "{text:?}");
        assert_eq!(PathSegment::try_from(text), Err(error), "{text:?}");
        assert_eq!(text.parse::<PathSegment>(), Err(error), "{text:?}");
    }
}

#[test]
fn reserved_names_only_match_whole_segments() -> Result<(), PathSegmentError> {
    for text in [".hidden", "a..b", "...", "file."] {
        assert_eq!(text.parse::<PathSegment>()?.as_str(), text);
    }
    Ok(())
}

#[test]
fn segments_preserve_colons_and_backslashes() -> Result<(), PathSegmentError> {
    for text in ["a:b", r"a\b", r"C:\logs"] {
        PathSegment::validate(text)?;
        assert_eq!(PathSegment::try_from(text)?.as_str(), text);
        assert_eq!(text.parse::<PathSegment>()?.as_str(), text);
    }
    Ok(())
}

// 验证单段长度按 UTF-8 字节计算，恰好达到上限时通过，超出一个字节时失败。
#[test]
fn segment_limit_counts_utf8_bytes() -> Result<(), PathSegmentError> {
    let name = format!("{}图", "a".repeat(MAX_PATH_SEGMENT_BYTES - "图".len()));
    PathSegment::validate(&name)?;
    assert_eq!(PathSegment::try_from(name.as_str())?.as_str(), name);

    let over = format!("{name}a");
    assert_eq!(PathSegment::validate(&over), Err(PathSegmentError::TooLong));
    assert_eq!(over.parse::<PathSegment>(), Err(PathSegmentError::TooLong));
    Ok(())
}
