//! Each case checks a standalone consumer in src/bin/<name>.rs.
//! Negative cases match the primary source, optional rustc code and key phrases.
//! A single derive can report the same missing bound on multiple generated impls.
#![cfg(feature = "derive")]

use serde_json::Value;
use std::{
    env,
    error::Error,
    path::Path,
    process::{Command, Output},
};

fn compile(name: &str) -> std::io::Result<Output> {
    Command::new(env!("CARGO"))
        .args([
            "check",
            "--locked",
            "--message-format=json",
            "--manifest-path",
            "tests/compile/Cargo.toml",
        ])
        .arg("--target-dir")
        .arg(env::var_os("CARGO_TARGET_DIR").unwrap_or_else(|| "target".into()))
        .args(["--bin", name])
        .output()
}

fn check(name: &str, code: Option<&str>, fragments: &[&str]) -> Result<(), Box<dyn Error>> {
    let output = compile(name)?;
    let mut saw_expected_error = false;
    let source = format!("{name}.rs");
    for line in std::str::from_utf8(&output.stdout)?.lines() {
        let event: Value = serde_json::from_str(line)?;
        let message = &event["message"];
        if event["reason"] != "compiler-message" || message["level"] != "error" {
            continue;
        }
        let primary = message["spans"]
            .as_array()
            .and_then(|spans| spans.iter().find(|span| span["is_primary"] == true));
        let matches = primary.is_some_and(|span| {
            let file = span["file_name"].as_str().unwrap_or_default();
            let label = span["label"].as_str().unwrap_or_default();
            let text = message["message"].as_str().unwrap_or_default();
            Path::new(file).ends_with(&source)
                && fragments
                    .iter()
                    .all(|part| text.contains(part) || label.contains(part))
        });
        assert!(
            !fragments.is_empty()
                && event["target"]["name"] == name
                && message["code"]["code"].as_str() == code
                && matches,
            "{name}: unexpected diagnostic:\n{}",
            message["rendered"].as_str().unwrap_or_default()
        );
        saw_expected_error = true;
    }

    let stderr = String::from_utf8_lossy(&output.stderr);
    if fragments.is_empty() {
        assert!(output.status.success(), "{name}: {stderr}");
    } else {
        assert!(
            !output.status.success() && saw_expected_error,
            "{name}: expected {code:?} {fragments:?}, got {}\n{stderr}",
            output.status
        );
    }
    Ok(())
}

macro_rules! case {
    ($name:ident, $code:expr $(, $part:literal)*) => {
        #[test]
        fn $name() -> Result<(), Box<dyn Error>> {
            check(stringify!($name), $code, &[$($part),*])
        }
    };
}

mod pass {
    use super::*;

    case!(single_capability, None);
    case!(all_capabilities, None);
    case!(multiple_attributes, None);
    case!(foreign_id_attributes, None);
    case!(generic_id, None);
    case!(owned_value, None);
    case!(custom_error, None);
    case!(manual_implementations, None);
    case!(composite_key, None);

    #[test]
    fn legacy_attributes_warn_once_at_the_first_id() -> Result<(), Box<dyn Error>> {
        let output = compile("legacy_attributes")?;
        assert!(
            output.status.success(),
            "{}",
            String::from_utf8_lossy(&output.stderr)
        );
        let mut warnings = 0;
        for line in std::str::from_utf8(&output.stdout)?.lines() {
            let event: Value = serde_json::from_str(line)?;
            let message = &event["message"];
            if event["target"]["name"] != "legacy_attributes"
                || message["code"]["code"] != "deprecated"
            {
                continue;
            }
            assert_eq!(message["level"], "warning");
            assert!(
                message["message"]
                    .as_str()
                    .unwrap_or_default()
                    .contains("use #[ah_id(...)] instead of #[id(...)]")
            );
            let span = &message["spans"][0];
            assert_eq!(span["is_primary"], true);
            assert_eq!(span["text"][0]["text"], "#[id(display)]");
            warnings += 1;
        }
        assert_eq!(warnings, 1);
        Ok(())
    }
}

mod shape {
    use super::*;

    case!(public_field, None, "field must be private");
    case!(restricted_field, None, "field must be private");
    case!(multiple_fields, None, "exactly one field");
    case!(zero_fields, None, "exactly one field");
    case!(named_field, None, "tuple struct");
    case!(unit_struct, None, "tuple struct");
    case!(enum_id, None, "tuple struct");
    case!(union_id, None, "tuple struct");
    case!(
        field_attribute,
        None,
        "#[ah_id(...)]",
        "on the struct, not the field"
    );
}

mod options {
    use super::*;

    case!(
        missing_options,
        None,
        "at least one capability",
        "#[ah_id(...)]"
    );
    case!(bare_attribute, None, "attribute arguments", "ah_id");
    case!(empty_options, None, "at least one capability");
    case!(unknown_option, None, "unknown Id option");
    case!(duplicate_option, None, "duplicate Id capability");
    case!(duplicate_attributes, None, "duplicate Id capability");
    case!(option_assignment, None, "bare flags", "#[ah_id(display)]");
    case!(option_arguments, None, "bare flags", "#[ah_id(display)]");
    case!(unsupported_generate, Some("E0277"), "Opaque", "Generate");
    case!(unsupported_parse, Some("E0277"), "Opaque", "FromStr");
    case!(unsupported_display, Some("E0277"), "Opaque", "Display");
}

mod api {
    use super::*;

    case!(mixed_ids, Some("E0308"), "AssetId", "MountId");
    case!(private_constructor, Some("E0603"), "private", "Id");
    case!(no_new, Some("E0599"), "new", "Id");
    case!(no_generate, Some("E0277"), "Generate");
    case!(no_parse, Some("E0277"), "FromStr");
    case!(no_try_from_str, Some("E0277"), "From<", "str>");
    case!(no_try_from_string, Some("E0277"), "From<String>");
    case!(no_display, Some("E0277"), "Display");
    case!(no_as_ref, Some("E0277"), "AsRef<u32>");
    case!(no_deref, Some("E0277"), "Deref");
    case!(no_default, Some("E0277"), "Default");
    case!(no_deref_mut, Some("E0277"), "DerefMut");
    case!(no_from_value, Some("E0277"), "From<u32>");
}
