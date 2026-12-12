use ah_vfs::application::driver_error::LifecycleFailure;
use ah_vfs_storage::{
    AttributeSupport, Capabilities, DirectorySupport, MutationBinding, ReadSupport, RenameSupport,
    WriteModes, WriteSupport,
};
use std::error::Error;
use vfs_plugin_codec::decode_capabilities;
use vfs_plugin_protocol::{self as p, Capability};

#[test]
fn contradictory_wire_capabilities_fail_before_constructing_a_declaration()
-> Result<(), Box<dyn Error>> {
    for wire in [
        vec![Capability::AtomicPublish as i32],
        vec![Capability::EmptyDirs as i32],
        vec![Capability::CreateDir as i32],
        vec![Capability::PermissionsWrite as i32],
        vec![Capability::Prefix as i32, Capability::Hierarchical as i32],
    ] {
        let error = decode_capabilities(&wire)
            .err()
            .ok_or("accepted invalid declaration")?;
        assert_eq!(
            error
                .lifecycle_error()
                .ok_or("invalid declaration")?
                .failure(),
            LifecycleFailure::InvalidDeclaration
        );
    }
    Ok(())
}

#[test]
fn valid_capabilities_round_trip_and_unknown_optional_values_do_not_enable_features()
-> Result<(), Box<dyn Error>> {
    for directories in [
        DirectorySupport::hierarchical(true, true),
        DirectorySupport::prefix(true, true),
    ] {
        let declared = Capabilities::default()
            .with_stat(true)
            .with_list(true)
            .with_read_link(true)
            .with_read(ReadSupport::Range)
            .with_write(WriteSupport::staged(WriteModes::Both, true))
            .with_directories(directories)
            .with_remove(true)
            .with_rename(RenameSupport::Both)
            .with_permissions(AttributeSupport::ReadWrite)
            .with_xattrs(AttributeSupport::Read);
        let mut wire = p::encode_capabilities(declared);
        wire.push(i32::MAX);
        assert_eq!(decode_capabilities(&wire)?, declared);
    }
    assert_eq!(decode_capabilities(&[i32::MAX])?, Capabilities::default());
    Ok(())
}

#[test]
fn mutation_binding_round_trips_through_plugin_declarations() -> Result<(), Box<dyn Error>> {
    for binding in [
        MutationBinding::ParentPinned,
        MutationBinding::FinalSlotAtomic,
    ] {
        let declared = Capabilities::default().with_mutation_binding(binding);
        assert_eq!(
            decode_capabilities(&p::encode_capabilities(declared))?,
            declared
        );
    }
    assert_eq!(
        Capabilities::default().mutation_binding(),
        MutationBinding::ParentPinned
    );
    Ok(())
}

#[test]
fn publication_guarantees_round_trip_for_every_pair_of_modes() -> Result<(), Box<dyn Error>> {
    use ah_vfs_storage::{
        Operation,
        Publication::{Atomic, Staged},
        WriteMode,
    };
    for new in [None, Some(Staged), Some(Atomic)] {
        for replace in [None, Some(Staged), Some(Atomic)] {
            let caps = Capabilities::default().with_write(WriteSupport::per_mode(new, replace));
            let wire = p::encode_capabilities(caps);
            assert_eq!(decode_capabilities(&wire)?, caps);
            assert_eq!(
                caps.require(Operation::Write).is_ok(),
                new.is_some() || replace.is_some()
            );
            for (mode, strongest) in [
                (WriteMode::CreateNew, new),
                (WriteMode::CreateOrReplace, replace),
            ] {
                assert_eq!(
                    caps.require_write_mode(mode, Staged).is_ok(),
                    strongest.is_some()
                );
                assert_eq!(
                    caps.require_write_mode(mode, Atomic).is_ok(),
                    strongest == Some(Atomic)
                );
            }
            let mixed = new.is_some() && replace.is_some() && new != replace;
            assert_eq!(
                wire.contains(&(Capability::AtomicPublish as i32)),
                !mixed && [new, replace].contains(&Some(Atomic))
            );
            if mixed {
                let legacy = [Capability::WriteNew as i32, Capability::WriteReplace as i32];
                assert_eq!(
                    decode_capabilities(&legacy)?.write(),
                    WriteSupport::staged(WriteModes::Both, false)
                );
            }
        }
    }
    for wire in [
        vec![Capability::AtomicWriteNew as i32],
        vec![
            Capability::WriteNew as i32,
            Capability::AtomicWriteReplace as i32,
        ],
        vec![
            Capability::WriteReplace as i32,
            Capability::AtomicPublish as i32,
            Capability::AtomicWriteReplace as i32,
        ],
    ] {
        assert!(decode_capabilities(&wire).is_err());
    }
    Ok(())
}
