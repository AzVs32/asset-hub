use ah_vfs::application::driver_error::LifecycleFailure;
use ah_vfs_storage::{
    AttributeSupport, Capabilities, DirectorySupport, MutationBinding, Publication, ReadSupport,
    RenameSupport, WriteSupport,
};
use std::error::Error;
use vfs_plugin_codec::decode_capabilities;
use vfs_plugin_protocol::{self as p, Capability};

#[test]
fn contradictory_wire_capabilities_fail_before_constructing_a_declaration()
-> Result<(), Box<dyn Error>> {
    for wire in [
        vec![
            Capability::CreateNewStaged as i32,
            Capability::CreateNewAtomic as i32,
        ],
        vec![
            Capability::CreateOrReplaceAtomic as i32,
            Capability::CreateOrReplaceStaged as i32,
        ],
        vec![Capability::CreateNewAtomic as i32; 2],
        vec![Capability::Unspecified as i32],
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
fn valid_capabilities_round_trip_and_unknown_tags_are_rejected() -> Result<(), Box<dyn Error>> {
    for directories in [
        DirectorySupport::hierarchical(true, true),
        DirectorySupport::prefix(true, true),
    ] {
        let declared = Capabilities::default()
            .with_stat(true)
            .with_list(true)
            .with_read_link(true)
            .with_read(ReadSupport::Range)
            .with_write(WriteSupport {
                create_new: Some(Publication::Atomic),
                create_or_replace: Some(Publication::Atomic),
            })
            .with_directories(directories)
            .with_remove(true)
            .with_rename(RenameSupport::Both)
            .with_permissions(AttributeSupport::ReadWrite)
            .with_xattrs(AttributeSupport::Read);
        assert_eq!(
            decode_capabilities(&p::encode_capabilities(declared))?,
            declared
        );
    }
    assert!(decode_capabilities(&[i32::MAX]).is_err());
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
    use Publication::{Atomic, Staged};
    for (create_new, new_tag) in [
        (None, None),
        (Some(Staged), Some(Capability::CreateNewStaged)),
        (Some(Atomic), Some(Capability::CreateNewAtomic)),
    ] {
        for (create_or_replace, replace_tag) in [
            (None, None),
            (Some(Staged), Some(Capability::CreateOrReplaceStaged)),
            (Some(Atomic), Some(Capability::CreateOrReplaceAtomic)),
        ] {
            let caps = Capabilities::default().with_write(WriteSupport {
                create_new,
                create_or_replace,
            });
            let wire = p::encode_capabilities(caps);
            let expected: Vec<i32> = new_tag
                .into_iter()
                .chain(replace_tag)
                .map(i32::from)
                .collect();
            assert_eq!(wire, expected);
            assert_eq!(decode_capabilities(&wire)?, caps);
        }
    }
    Ok(())
}
