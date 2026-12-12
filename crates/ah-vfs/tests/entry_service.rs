use ah_vfs::application::mount_runtime::MountRuntime;
use ah_vfs_storage::{ContractViolation, Failure, Operation, Rejection, StorageError};
mod common;

use ah_vfs::application::driver_catalog::DriverCatalog;
use ah_vfs::application::driver_info::DriverInfo;
use ah_vfs::application::dto::*;
use ah_vfs::application::error::EntryError;
use ah_vfs::application::port::{DriverFuture, Storage, StorageFuture};
use ah_vfs::application::service::{EntryService, MountService};
use ah_vfs::domain::namespace::{ChildMountPolicy, VirtualPath};
use ah_vfs::domain::{DriverInstance, DriverKey, InstanceId};
use ah_vfs::infrastructure::mount_repository::SqliteMountRepository;
use ah_vfs_storage::{
    BackendFailure, DirectoryPage, Entry, EntryType, PageSize, StoragePath,
    adapter::{BoundListRequest, DirectoryIdentity, DirectorySelection},
};

use std::{
    error::Error,
    num::NonZeroUsize,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

#[derive(Clone)]
enum Response {
    Normal,
    WrongBinding,
    RepeatedFirstPage(Arc<AtomicBool>),
    RetiredAfterScan,
}

struct TestDriver {
    info: DriverInfo,
    response: Response,
}
fn test_capabilities() -> ah_vfs_storage::Capabilities {
    ah_vfs_storage::Capabilities::default()
        .with_stat(true)
        .with_list(true)
}
struct TestStorage {
    instance: InstanceId,
    response: Response,
    retired: AtomicBool,
}

impl common::Backend for TestDriver {
    fn info(&self) -> &DriverInfo {
        &self.info
    }
    fn open(
        &self,
        context: ah_vfs::application::port::OpenContext,
    ) -> DriverFuture<'_, Arc<dyn Storage>> {
        let instance = context.instance_id().clone();
        Box::pin(async move {
            Ok(Arc::new(TestStorage {
                instance,
                response: self.response.clone(),
                retired: AtomicBool::new(false),
            }) as Arc<dyn Storage>)
        })
    }
}

fn invalid_metadata(
    operation: Operation,
    cause: impl Error + Send + Sync + 'static,
) -> StorageError {
    StorageError::without_effects(
        operation,
        Failure::Contract(ContractViolation::InvalidResponse),
        Some(Box::new(cause)),
    )
}

impl Storage for TestStorage {
    fn capabilities(&self) -> ah_vfs_storage::Capabilities {
        test_capabilities()
    }

    fn is_stale(&self) -> bool {
        self.retired.load(Ordering::Relaxed)
    }
    fn chunk_size(&self) -> NonZeroUsize {
        NonZeroUsize::MIN
    }
    fn begin_lookup(
        &self,
        operation: Operation,
    ) -> StorageFuture<'_, Box<dyn ah_vfs::application::port::OperationLookup>> {
        let size = if self.instance.as_str() == "leaf" {
            42
        } else {
            7
        };
        Box::pin(async move { Ok(Box::new(common::TestLookup::new(operation, size)) as _) })
    }

    fn resume_directory<'a>(
        &'a self,
        _: &'a ah_vfs_storage::DirectoryCursor,
    ) -> StorageFuture<'a, DirectorySelection> {
        Box::pin(async { Ok(common::TestLookup::selection()) })
    }

    fn list_page<'a>(&'a self, bound: &'a BoundListRequest) -> StorageFuture<'a, DirectoryPage> {
        Box::pin(async move {
            if matches!(self.response, Response::RetiredAfterScan) && bound.after().is_some() {
                self.retired.store(true, Ordering::Relaxed);
            }
            if matches!(self.response, Response::WrongBinding) {
                let request = ah_vfs_storage::ListRequest::new(StoragePath::root(), bound.size());
                let wrong = DirectorySelection::from_lookup(
                    StoragePath::root(),
                    DirectoryIdentity::from_bytes([2; 16]),
                );
                let wrong = request.into_bound(wrong).map_err(|cause| {
                    StorageError::without_effects(
                        Operation::List,
                        Failure::InvalidBinding,
                        Some(Box::new(cause)),
                    )
                })?;
                return DirectoryPage::new(&wrong, vec![], false)
                    .map_err(|cause| invalid_metadata(Operation::List, cause));
            }
            let first;
            let bound = if matches!(&self.response, Response::RepeatedFirstPage(repeat) if repeat.load(Ordering::Relaxed))
            {
                first = ah_vfs_storage::ListRequest::new(
                    bound.selection().address().clone(),
                    bound.size(),
                )
                .into_bound(bound.selection().clone())
                .map_err(|cause| invalid_metadata(Operation::List, cause))?;
                &first
            } else {
                bound
            };
            let mut names = ["a", "docs", "z"]
                .into_iter()
                .filter(|name| bound.after().is_none_or(|after| *name > after.as_str()));
            // A backend can deliberately return short pages.
            let entries = names
                .next()
                .map(|name| {
                    let path = StoragePath::parse(name)
                        .map_err(|cause| invalid_metadata(Operation::List, cause))?;
                    Entry::new(path, EntryType::file(Some(1)), None)
                        .map_err(|cause| invalid_metadata(Operation::List, cause))
                })
                .transpose()?
                .into_iter()
                .collect();
            DirectoryPage::new(bound, entries, names.next().is_some())
                .map_err(|cause| invalid_metadata(Operation::List, cause))
        })
    }
}

async fn services(response: Response) -> TestResult<(EntryService, MountService)> {
    let key = DriverKey::parse("fake")?;
    let mut drivers = DriverCatalog::new();
    common::register(
        &mut drivers,
        common::managed(Arc::new(TestDriver {
            info: DriverInfo::builder()
                .capabilities(test_capabilities())
                .key(key.clone())
                .name("Test".into())
                .version(semver::Version::new(0, 1, 0))
                .child_mount_policy(ChildMountPolicy::Allow)
                .build(),
            response,
        })),
    )?;
    let drivers = Arc::new(drivers);
    let repository = Arc::new(SqliteMountRepository::in_memory().await?);
    let runtime = Arc::new({
        let drivers = drivers;
        let records = common::Records::seeded(&drivers, &["root", "leaf"])?;
        MountRuntime::new(repository, drivers, records, None)
    });
    let files = EntryService::new(runtime.clone());
    let mounts = MountService::new(runtime);
    mounts
        .initialize_root(DriverInstance::new(key, InstanceId::parse("root")?))
        .await?;
    Ok((files, mounts))
}

#[tokio::test]
async fn resolves_the_deepest_driver_instance_and_maps_metadata_to_virtual_paths() -> TestResult {
    let (files, mounts) = services(Response::Normal).await?;
    mounts
        .mount(MountRequest {
            virtual_path: VirtualPath::parse("/docs")?,
            driver_instance: DriverInstance::new(
                DriverKey::parse("fake")?,
                InstanceId::parse("leaf")?,
            ),
        })
        .await?;
    let entry = files
        .stat_entry(&VirtualPath::parse("/docs/inside")?)
        .await?;
    assert_eq!(entry.path.as_str(), "/docs/inside");
    assert_eq!(entry.kind, EntryType::file(Some(42)));
    assert_eq!(
        files
            .stat_entry(&VirtualPath::parse("/docs-old")?)
            .await?
            .kind,
        EntryType::file(Some(7))
    );
    Ok(())
}

#[tokio::test]
async fn namespace_pagination_keeps_overlay_order_and_validates_virtual_checkpoints() -> TestResult
{
    let (files, mounts) = services(Response::Normal).await?;
    let mounted = mounts
        .mount(MountRequest {
            virtual_path: VirtualPath::parse("/docs")?,
            driver_instance: DriverInstance::new(
                DriverKey::parse("fake")?,
                InstanceId::parse("leaf")?,
            ),
        })
        .await?;
    let root = VirtualPath::root();
    let size = PageSize::new(1)?;
    let first = files
        .list_entries(&root, DirQuery { cursor: None, size })
        .await?;
    assert_eq!(first.entries[0].path.as_str(), "/a");
    let cursor = first.continuation.ok_or("expected virtual checkpoint")?;
    assert!(matches!(
        files
            .list_entries(
                &VirtualPath::parse("/docs")?,
                DirQuery {
                    cursor: Some(cursor.clone()),
                    size
                }
            )
            .await,
        Err(EntryError::CursorPathMismatch)
    ));
    let second = files
        .list_entries(
            &root,
            DirQuery {
                cursor: Some(cursor.clone()),
                size,
            },
        )
        .await?;
    assert_eq!(second.entries[0].path.as_str(), "/docs");
    assert_eq!(
        second.entries[0].origin,
        EntryOrigin::MountPoint { enabled: true }
    );
    let third = files
        .list_entries(
            &root,
            DirQuery {
                cursor: second.continuation,
                size,
            },
        )
        .await?;
    assert_eq!(third.entries[0].path.as_str(), "/z");
    assert!(third.continuation.is_none());
    mounts.disable(mounted.id).await?;
    assert!(
        matches!(files.list_entries(&root, DirQuery { cursor: Some(cursor), size }).await,
        Err(EntryError::Storage(error)) if error.failure() == Failure::Backend(BackendFailure::Stale))
    );
    Ok(())
}

#[tokio::test]
async fn virtual_cursor_rejects_a_retired_instance() -> TestResult {
    let (files, _) = services(Response::RetiredAfterScan).await?;
    let root = VirtualPath::root();
    let size = PageSize::new(1)?;
    let first = files
        .list_entries(&root, DirQuery { cursor: None, size })
        .await?;
    let cursor = first.continuation.ok_or("expected continuation")?;
    assert!(
        matches!(files.list_entries(&root, DirQuery { cursor: Some(cursor), size }).await,
        Err(EntryError::Storage(error)) if error.failure() == Failure::Backend(BackendFailure::Stale))
    );
    Ok(())
}

#[tokio::test]
async fn adapter_must_resume_the_directory_requested_by_the_cursor() -> TestResult {
    use ah_vfs::resolve::StorageOperations;
    use ah_vfs::resolve::operand::{ListOperand, ListOperandTarget};
    use ah_vfs_storage::{DirectoryCursor, EntryName, MutationOutcome};

    let storage = TestStorage {
        instance: InstanceId::parse("root")?,
        response: Response::Normal,
        retired: AtomicBool::new(false),
    };
    let cursor = DirectoryCursor::from_checkpoint(
        DirectorySelection::from_lookup(
            StoragePath::root(),
            DirectoryIdentity::from_bytes([2; 16]),
        ),
        EntryName::parse("a")?,
    )?;
    let request = ListOperand::new(ListOperandTarget::Continue(cursor), PageSize::DEFAULT);
    let error = storage
        .select_directory(&request, Default::default())
        .await
        .err()
        .ok_or("wrong directory identity accepted")?;
    assert_eq!(
        error.failure(),
        Failure::Contract(ContractViolation::InvalidPage)
    );
    assert_eq!(error.outcome(), MutationOutcome::Unchanged);
    Ok(())
}

#[tokio::test]
async fn page_from_another_binding_is_rejected() -> TestResult {
    let (files, _) = services(Response::WrongBinding).await?;
    assert!(matches!(
        files
            .list_entries(&VirtualPath::root(), Default::default())
            .await,
        Err(EntryError::Storage(error))
            if error.failure() == Failure::Contract(ContractViolation::InvalidPage)
    ));
    Ok(())
}

#[tokio::test]
async fn repeated_first_page_is_rejected_by_direct_and_mounted_listing() -> TestResult {
    use ah_vfs::resolve::StorageOperations;
    use ah_vfs::resolve::operand::{ListOperand, ListOperandTarget};
    use ah_vfs::resolve::path::PathExpr;
    use ah_vfs_storage::{DirectoryPageError, MutationOutcome};

    let repeat = Arc::new(AtomicBool::new(true));
    let response = Response::RepeatedFirstPage(repeat.clone());
    let size = PageSize::new(1)?;
    let storage = TestStorage {
        instance: InstanceId::parse("root")?,
        response: response.clone(),
        retired: AtomicBool::new(false),
    };
    let first = ListOperand::new(ListOperandTarget::Path(PathExpr::parse("/")?), size);
    let page = storage.list_entries(&first, Default::default()).await?;
    let cursor = page.continuation().ok_or("expected storage continuation")?;
    let next = ListOperand::new(ListOperandTarget::Continue(cursor), size);
    let direct_error = storage
        .list_entries(&next, Default::default())
        .await
        .err()
        .ok_or("direct listing accepted the first page again")?;

    // The mounted listing may look ahead before returning its first page.
    repeat.store(false, Ordering::Relaxed);
    let (files, _) = services(response).await?;
    let root = VirtualPath::root();
    let page = files
        .list_entries(&root, DirQuery { cursor: None, size })
        .await?;
    let cursor = page.continuation.ok_or("expected virtual continuation")?;
    repeat.store(true, Ordering::Relaxed);
    let EntryError::Storage(virtual_error) = files
        .list_entries(
            &root,
            DirQuery {
                cursor: Some(cursor),
                size,
            },
        )
        .await
        .err()
        .ok_or("virtual listing accepted the first page again")?
    else {
        return Err("expected storage error from virtual listing".into());
    };

    for error in [direct_error, virtual_error] {
        assert_eq!(error.operation(), Operation::List);
        assert_eq!(
            error.failure(),
            Failure::Contract(ContractViolation::InvalidPage)
        );
        assert_eq!(error.outcome(), MutationOutcome::Unchanged);
        assert_eq!(
            error.source().and_then(|source| source.downcast_ref()),
            Some(&DirectoryPageError::BeforeCursor),
        );
    }
    Ok(())
}

#[tokio::test]
async fn mount_points_and_synthetic_dirs_keep_distinct_namespace_behavior() -> TestResult {
    let (files, mounts) = services(Response::Normal).await?;
    let nested = VirtualPath::parse("/docs/nested")?;
    let mounted = mounts
        .mount(MountRequest {
            virtual_path: nested.clone(),
            driver_instance: DriverInstance::new(
                DriverKey::parse("fake")?,
                InstanceId::parse("leaf")?,
            ),
        })
        .await?;
    let ancestor = VirtualPath::parse("/docs")?;
    let root = files.stat_entry(&VirtualPath::root()).await?;
    assert_eq!(root.origin, EntryOrigin::MountPoint { enabled: true });
    assert_eq!(root.kind, EntryType::Directory);
    let synthetic = files.stat_entry(&ancestor).await?;
    assert_eq!(synthetic.origin, EntryOrigin::SyntheticDir);
    assert_eq!(synthetic.kind, EntryType::Directory);
    let leaf = files.stat_entry(&nested).await?;
    assert_eq!(leaf.origin, EntryOrigin::MountPoint { enabled: true });
    assert_eq!(leaf.kind, EntryType::Directory);

    for path in [VirtualPath::root(), ancestor.clone(), nested.clone()] {
        let error = files
            .read_file(ReadFileRequest {
                path: path.clone(),
                range: ah_vfs_storage::ReadRange::new(0, None)?,
            })
            .await
            .err()
            .ok_or("namespace dir is not a file")?;
        assert_eq!(
            error.storage_error().ok_or("storage error")?.failure(),
            Failure::Rejected(Rejection::IsDirectory)
        );
        assert!(matches!(
            files.create_dir(CreateDirRequest::new(path.as_str(), ah_vfs::resolve::operand::CreateDirectoryMode::Recursive)?).await,
            Err(EntryError::MountBoundary(boundary)) if boundary == path
        ));
    }

    mounts.disable(mounted.id).await?;
    // A disabled submount still creates and shadows its synthetic ancestor.
    let page = files.list_entries(&ancestor, DirQuery::default()).await?;
    assert_eq!(page.entries.len(), 1);
    assert_eq!(page.entries[0].path, nested);
    assert_eq!(
        page.entries[0].origin,
        EntryOrigin::MountPoint { enabled: false }
    );
    assert!(matches!(files.stat_entry(&nested).await,
        Err(EntryError::Table(ah_vfs::domain::namespace::MountTableError::Disabled(id))) if id == mounted.id
    ));
    let error = files
        .read_file(ReadFileRequest {
            path: nested,
            range: ah_vfs_storage::ReadRange::new(0, None)?,
        })
        .await
        .err()
        .ok_or("disabled mount")?;
    assert!(matches!(error,
        EntryError::Table(ah_vfs::domain::namespace::MountTableError::Disabled(id)) if id == mounted.id
    ));
    Ok(())
}
