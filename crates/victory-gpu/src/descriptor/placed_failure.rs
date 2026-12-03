//! Classify failed placed-texture mirrors without confusing reads and writes.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Failure {
    ShaderNullAddress,
    Shader,
    UnorderedNullAddress,
    Unordered,
}

impl Failure {
    pub(super) fn new(unordered: bool, address: u64) -> Self {
        match (unordered, address == 0) {
            (false, true) => Self::ShaderNullAddress,
            (false, false) => Self::Shader,
            (true, true) => Self::UnorderedNullAddress,
            (true, false) => Self::Unordered,
        }
    }

    pub(super) fn index(self) -> usize {
        match self {
            Self::ShaderNullAddress => 0,
            Self::Shader => 1,
            Self::UnorderedNullAddress => 2,
            Self::Unordered => 3,
        }
    }

    pub(super) fn message(self) -> &'static str {
        match self {
            Self::ShaderNullAddress => "placed shader texture view at zero address not mirrored (null SRV; no texture data)",
            Self::Shader => "placed shader texture view not mirrored (null SRV; texture reads unavailable)",
            Self::UnorderedNullAddress => "placed unordered texture view at zero address not mirrored (null UAV; writes discarded)",
            Self::Unordered => "placed unordered texture view not mirrored (null UAV; writes discarded)",
        }
    }
}

#[cfg(test)]
mod tests {
    use super::Failure;

    #[test]
    fn failed_reads_and_writes_have_distinct_diagnostics() {
        for address in [0, 0x1234_5678] {
            let read = Failure::new(false, address);
            let write = Failure::new(true, address);
            assert_ne!(read.index(), write.index());
            assert!(read.message().contains("SRV"));
            assert!(!read.message().contains("writes"));
            assert!(write.message().contains("UAV"));
            assert!(write.message().contains("writes discarded"));
        }
    }

    #[test]
    fn zero_address_is_distinguished_for_either_view() {
        assert_ne!(Failure::new(false, 0), Failure::new(false, 1));
        assert_ne!(Failure::new(true, 0), Failure::new(true, 1));
        assert!(Failure::new(false, 0).message().contains("zero address"));
        assert!(Failure::new(true, 0).message().contains("zero address"));
    }
}
