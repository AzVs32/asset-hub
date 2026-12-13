use ah_id::InvalidIdError;
use std::error::Error;

#[test]
fn invalid_id_error_has_a_stable_public_contract() {
    fn standard_error<T: Error + Send + Sync + 'static>() {}
    standard_error::<InvalidIdError>();
    assert_eq!(InvalidIdError.to_string(), "invalid identifier");
    assert!(InvalidIdError.source().is_none());
}

#[cfg(any(feature = "uuid_v7", feature = "ulid", feature = "nanoid"))]
mod builtins {
    use ah_id::{Generate, InvalidIdError};
    use std::{
        collections::{BTreeSet, HashSet},
        error::Error,
        fmt::{Debug, Display},
        hash::{BuildHasher, Hash},
        str::FromStr,
    };

    // All three text entry points must agree; valid values must round-trip through display.
    fn parse_consistently<T>(text: &str) -> Result<T, InvalidIdError>
    where
        T: Debug + Eq + Display + FromStr<Err = InvalidIdError>,
        for<'a> T: TryFrom<&'a str, Error = InvalidIdError>,
        T: TryFrom<String, Error = InvalidIdError>,
    {
        let parsed = text.parse::<T>();
        assert_eq!(T::try_from(text), parsed);
        assert_eq!(T::try_from(text.to_owned()), parsed);
        if let Ok(value) = &parsed {
            assert_eq!(value.to_string().parse::<T>(), parsed);
        }
        parsed
    }

    fn check_value_contract<T, Raw>(
        new: fn() -> T,
        samples: [&str; 2],
    ) -> Result<(), InvalidIdError>
    where
        T: Generate
            + Copy
            + Debug
            + Ord
            + Hash
            + Display
            + AsRef<Raw>
            + FromStr<Err = InvalidIdError>,
        for<'a> T: TryFrom<&'a str, Error = InvalidIdError>,
        T: TryFrom<String, Error = InvalidIdError>,
        Raw: Display,
    {
        // Only fixed, distinct inputs are required to produce different identities.
        let first = parse_consistently::<T>(samples[0])?;
        let second = parse_consistently::<T>(samples[1])?;
        assert_ne!(first, second);
        assert!(!first.cmp(&second).is_eq());
        let mut hashed = HashSet::from([first, second]);
        let mut ordered = BTreeSet::from([first, second]);
        assert_eq!(hashed.len(), 2);
        assert_eq!(ordered.len(), 2);

        for value in [first, second, new(), T::generate()] {
            let text = value.to_string();
            assert_eq!(value.as_ref().to_string(), text);
            let restored = parse_consistently::<T>(&text)?;
            let copied = value;
            #[expect(clippy::clone_on_copy, reason = "Test Clone independently of Copy")]
            let cloned = Clone::clone(&value);
            assert_eq!(hashed.insert(value), ordered.insert(value));
            for equivalent in [copied, cloned, restored] {
                assert_eq!(equivalent, value);
                assert!(value.cmp(&equivalent).is_eq());
                assert_eq!(value.partial_cmp(&equivalent), Some(value.cmp(&equivalent)));
                assert_eq!(
                    hashed.hasher().hash_one(value),
                    hashed.hasher().hash_one(equivalent)
                );
                assert!(!hashed.insert(equivalent));
                assert!(!ordered.insert(equivalent));
            }
        }

        let rejected = "invalid-input-marker!";
        assert!(parse_consistently::<T>(rejected).is_err_and(|error| {
            error.source().is_none()
                && error.to_string() == "invalid identifier"
                && !format!("{error:?}").contains(rejected)
        }));
        Ok(())
    }

    #[cfg(feature = "uuid_v7")]
    #[test]
    fn uuid_v7_value_contract() -> Result<(), InvalidIdError> {
        check_value_contract::<ah_id::UuidV7, uuid::Uuid>(
            ah_id::UuidV7::new,
            [
                "01900000-0000-7000-8247-bb680e5fe0c8",
                "01900000-0000-7000-8247-bb680e5fe0c9",
            ],
        )
    }

    #[cfg(feature = "ulid")]
    #[test]
    fn ulid_value_contract() -> Result<(), InvalidIdError> {
        check_value_contract::<ah_id::Ulid, ulid::Ulid>(
            ah_id::Ulid::new,
            ["00000000000000000000000000", "7ZZZZZZZZZZZZZZZZZZZZZZZZZ"],
        )
    }

    #[cfg(feature = "nanoid")]
    #[test]
    fn nanoid_value_contract() -> Result<(), InvalidIdError> {
        check_value_contract::<ah_id::NanoId, nid::Nanoid>(
            ah_id::NanoId::new,
            ["aA0_-bB1_-cC2_-dD3_-e", "aA0_-bB1_-cC2_-dD3_-f"],
        )
    }

    #[cfg(feature = "uuid_v7")]
    #[test]
    fn uuid_v7_validates_raw_values_and_text() -> Result<(), InvalidIdError> {
        let id = ah_id::UuidV7::generate();
        assert_eq!(id.as_ref().get_version_num(), 7);
        assert_eq!(id.as_ref().get_variant(), uuid::Variant::RFC4122);
        assert_eq!(ah_id::UuidV7::try_from(*id.as_ref())?, id);
        assert_eq!(parse_consistently::<ah_id::UuidV7>(&id.to_string())?, id);
        assert_eq!(
            parse_consistently::<ah_id::UuidV7>(&id.to_string().to_uppercase())?,
            id
        );

        let canonical = "01900000-0000-7000-8247-bb680e5fe0c8";
        let raw: uuid::Uuid = canonical.parse().map_err(|_| InvalidIdError)?;
        let expected = ah_id::UuidV7::try_from(raw)?;
        for text in [
            canonical.to_owned(),
            canonical.to_uppercase(),
            canonical.replace('-', ""),
        ] {
            assert_eq!(parse_consistently::<ah_id::UuidV7>(&text)?, expected);
        }
        for text in ["", "invalid-id"] {
            assert_eq!(
                parse_consistently::<ah_id::UuidV7>(text),
                Err(InvalidIdError)
            );
        }

        // These are well-formed UUIDs. Both entry points must reject their version or variant.
        for text in [
            "00000000-0000-0000-0000-000000000000",
            "ffffffff-ffff-ffff-ffff-ffffffffffff",
            "67e55044-10b1-426f-9247-bb680e5fe0c8",
            "01900000-0000-7000-0247-bb680e5fe0c8",
            "01900000-0000-7000-c247-bb680e5fe0c8",
            "01900000-0000-7000-e247-bb680e5fe0c8",
        ] {
            let raw: uuid::Uuid = text.parse().map_err(|_| InvalidIdError)?;
            assert_eq!(ah_id::UuidV7::try_from(raw), Err(InvalidIdError));
            assert_eq!(
                parse_consistently::<ah_id::UuidV7>(text),
                Err(InvalidIdError)
            );
        }
        Ok(())
    }

    #[cfg(feature = "ulid")]
    #[test]
    fn ulid_preserves_canonical_text_and_rejects_overflow() -> Result<(), InvalidIdError> {
        let id = ah_id::Ulid::generate();
        assert_eq!(id.to_string().len(), 26);
        assert_eq!(parse_consistently::<ah_id::Ulid>(&id.to_string())?, id);
        assert_eq!(
            parse_consistently::<ah_id::Ulid>("7zzzzzzzzzzzzzzzzzzzzzzzzz")?.to_string(),
            "7ZZZZZZZZZZZZZZZZZZZZZZZZZ"
        );
        for text in [
            "",
            "0",
            "0000000000000000000000000",
            "000000000000000000000000000",
            "80000000000000000000000000",
            "8ZZZZZZZZZZZZZZZZZZZZZZZZZ",
            "ZZZZZZZZZZZZZZZZZZZZZZZZZZ",
            "0000000000000000000000000!",
        ] {
            assert_eq!(parse_consistently::<ah_id::Ulid>(text), Err(InvalidIdError));
        }
        Ok(())
    }

    #[cfg(feature = "nanoid")]
    #[test]
    fn nanoid_checks_length_and_alphabet() -> Result<(), InvalidIdError> {
        let id = ah_id::NanoId::generate();
        let text = id.to_string();
        assert_eq!(text.len(), 21);
        assert!(
            text.bytes()
                .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-')
        );
        assert_eq!(parse_consistently::<ah_id::NanoId>(&text)?, id);
        let mixed = "aA0_-bB1_-cC2_-dD3_-e";
        assert_eq!(
            parse_consistently::<ah_id::NanoId>(mixed)?.to_string(),
            mixed
        );
        for text in [
            "",
            "short",
            "aaaaaaaaaaaaaaaaaaaa",
            "aaaaaaaaaaaaaaaaaaaaaa",
            "aaaaaaaaaaaaaaaaaaaa!",
            "aaaaaaaaaa\0aaaaaaaaaa",
            "aaaaaaaaaaaaaaaaaaaé",
        ] {
            assert_eq!(
                parse_consistently::<ah_id::NanoId>(text),
                Err(InvalidIdError)
            );
        }
        Ok(())
    }

    // Share generated values, boundary cases and Unicode inputs across all three ID types.
    fn check_generated_inputs<T>()
    where
        T: Generate + Debug + Eq + Display + FromStr<Err = InvalidIdError>,
        for<'a> T: TryFrom<&'a str, Error = InvalidIdError>,
        T: TryFrom<String, Error = InvalidIdError>,
    {
        for _ in 0..128 {
            let value = T::generate();
            let text = value.to_string();
            assert_eq!(parse_consistently::<T>(&text), Ok(value));
            for (position, ch) in text.char_indices() {
                for replacement in ["!", "\0", "é", "🦀"] {
                    let mut mutated = text.clone();
                    mutated.replace_range(position..position + ch.len_utf8(), replacement);
                    assert_eq!(
                        parse_consistently::<T>(&mutated),
                        Err(InvalidIdError),
                        "accepted invalid character {replacement:?} at byte {position}"
                    );
                }
            }
        }
        // Some of these inputs are valid. Require agreement without assuming rejection.
        for length in [0, 1, 20, 21, 22, 25, 26, 27, 32, 36, 37, 4096] {
            for ch in ['0', '7', '8', 'Z', '-', '_', '\0', 'é', '🦀'] {
                let _ = parse_consistently::<T>(&ch.to_string().repeat(length));
            }
        }
        for seed in 0..512u32 {
            let text: String = (0..seed % 65)
                .filter_map(|position| char::from_u32((seed * 8191 + position * 65537) % 0x110000))
                .collect();
            let _ = parse_consistently::<T>(&text);
        }
    }

    #[cfg(feature = "uuid_v7")]
    #[test]
    fn uuid_text_entry_points_agree_on_generated_inputs() {
        check_generated_inputs::<ah_id::UuidV7>();
    }

    #[cfg(feature = "ulid")]
    #[test]
    fn ulid_text_entry_points_agree_on_generated_inputs() {
        check_generated_inputs::<ah_id::Ulid>();
    }

    #[cfg(feature = "nanoid")]
    #[test]
    fn nanoid_text_entry_points_agree_on_generated_inputs() {
        check_generated_inputs::<ah_id::NanoId>();
    }
}
