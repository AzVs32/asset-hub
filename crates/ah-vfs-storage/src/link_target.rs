/// The exact bytes stored in a symbolic link. Reading a link preserves its
/// contents, including bytes that are invalid UTF-8.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct LinkTarget(Vec<u8>);

impl LinkTarget {
    /// Retain the bytes without parsing an address.
    pub fn new(bytes: Vec<u8>) -> Self {
        Self(bytes)
    }

    /// Borrow the exact target bytes.
    pub fn as_bytes(&self) -> &[u8] {
        &self.0
    }

    /// Transfer the original byte buffer.
    pub fn into_bytes(self) -> Vec<u8> {
        self.0
    }
}
