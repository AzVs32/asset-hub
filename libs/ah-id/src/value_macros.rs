// Each value owns its validation in FromStr. Both text conversions use that parser.
macro_rules! impl_value_traits {
    ($value:ty, $raw:ty) => {
        impl TryFrom<&str> for $value {
            type Error = $crate::InvalidIdError;

            fn try_from(value: &str) -> Result<Self, Self::Error> {
                value.parse()
            }
        }

        impl TryFrom<String> for $value {
            type Error = $crate::InvalidIdError;

            fn try_from(value: String) -> Result<Self, Self::Error> {
                value.parse()
            }
        }

        impl std::fmt::Display for $value {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                std::fmt::Display::fmt(&self.0, f)
            }
        }

        impl AsRef<$raw> for $value {
            fn as_ref(&self) -> &$raw {
                &self.0
            }
        }
    };
}

pub(super) use impl_value_traits;
