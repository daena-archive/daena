use super::*;
use crate::settings::AiProviderSettings;
use std::time::Instant;

fn import_note(project: &ProjectStore, path: &std::path::Path) {
    use daena_core::*;
    std::fs::write(path, "Imported harbour").unwrap();
    let staged = analyze_generic_documents(path, GenericDocumentImportLimits::default()).unwrap();
    let generation = project.content_generation().unwrap();
    let mut mapping = ImportMappingOverrides::default();
    mapping.global.entity_type = Some("note".into());
    let candidate = build_import_candidate_plan(
        ImportCandidatePlanBuild {
            session_id: "ai-refresh".into(),
            importer: staged.importer,
            source: staged.source,
            captured_content_generation: generation,
            current_content_generation: generation,
            manifest_fingerprint: "test".into(),
            objects: staged.objects.clone(),
            unsupported_count: staged.unsupported.len(),
            diagnostics: staged.diagnostics,
        },
        &mapping,
    )
    .unwrap();
    let plan = validate_import_candidate_plan(ImportValidationBuild {
        candidate,
        staged_objects: staged.objects,
        staged_assets: staged.assets,
        staged_unsupported: staged.unsupported,
        catalog: ImportMappingCatalog {
            asset_namespaces: BTreeMap::new(),
            fingerprint: "test".into(),
            entity_types: std::collections::BTreeSet::from(["note".into()]),
            fields: BTreeMap::new(),
            relationship_types: std::collections::BTreeSet::new(),
        },
        decisions: BTreeMap::new(),
        existing_targets: BTreeMap::new(),
        duplicate_targets: BTreeMap::new(),
    })
    .unwrap()
    .plan
    .unwrap();
    project
        .commit_external_import(&plan, Some(path), true, &Uuid::new_v4().to_string())
        .unwrap();
}

#[derive(Default)]
struct Recorder {
    inputs: std::cell::RefCell<Vec<String>>,
}
impl EmbeddingProvider for &Recorder {
    fn embed(&self, inputs: &[String]) -> Result<Vec<Vec<f32>>, IndexError> {
        self.inputs.borrow_mut().extend_from_slice(inputs);
        Ok(vec![vec![1.0, 0.0]; inputs.len()])
    }
}

#[test]
fn automatic_refresh_coalesces_saves_and_tracks_import_delete_restore_and_close() {
    let directory = std::env::temp_dir().join(format!("ai-refresh-{}", Uuid::new_v4()));
    std::fs::create_dir(&directory).unwrap();
    {
        let core = crate::new_shared_core();
        let session = crate::current_session(&core).unwrap();
        let (root, id) = {
            let mut service = session.core.lock().unwrap();
            let info = service
                .open_directory(crate::trusted_shell(), directory.join("project"))
                .unwrap();
            let project = service.project(crate::trusted_shell()).unwrap();
            project.set_ai_enabled(true).unwrap();
            let id = project
                .create_entity(daena_core::CreateEntity {
                    name: "Harbour".into(),
                    entity_type: None,
                })
                .unwrap()
                .id;
            (info.root, id)
        };
        let runtime = Arc::new(Mutex::new(AiRuntime::default()));
        attach_project_index(&runtime, &root);
        let settings = Arc::new(Mutex::new(SettingsStore::new(&directory)));
        let mut config = AppSettings::default();
        config.ai.project_bindings.insert(
            root.clone(),
            AiProviderSettings {
                id: "test".into(),
                endpoint: "http://127.0.0.1:1234/v1".into(),
                model: "chat".into(),
                embedding_model: "v1".into(),
                capabilities: vec!["text.embed".into()],
                ..Default::default()
            },
        );
        settings.lock().unwrap().save(&config).unwrap();
        let now = Instant::now();
        let tick =
            |ms| take_due_refresh(&core, &runtime, &settings, now + Duration::from_millis(ms));
        let recorder = Recorder::default();
        let run = |(target, work): (RefreshTarget, Rebuild)| {
            let provider = resolve_ai_provider(&config, Some(&root), true).unwrap();
            let (stamp, sources) = {
                let service = session.core.lock().unwrap();
                let project = service.project(crate::trusted_shell()).unwrap();
                let stamp = project_stamp(project, &root).unwrap();
                let sources = collect_sources(project, &root, &stamp).unwrap();
                (stamp, sources)
            };
            let job = RebuildJob {
                work: &work,
                core: &core,
                root: &root,
                stamp: &stamp,
                settings: &settings,
                binding: &target.binding,
                client: &recorder,
                background: true,
            };
            apply_changes(&job, &provider, sources)
        };
        let save = |body: &str| {
            session
                .core
                .lock()
                .unwrap()
                .project(crate::trusted_shell())
                .unwrap()
                .save_document(daena_core::SaveDocument {
                    entity_id: id.clone(),
                    body: body.into(),
                    format: Some("markdown".into()),
                })
                .unwrap();
        };
        save("first");
        assert!(tick(0).is_none() && tick(2000).is_none());
        let mut automatic = config.clone();
        automatic
            .ai
            .project_bindings
            .get_mut(&root)
            .unwrap()
            .automatic_index = true;
        settings.lock().unwrap().save(&automatic).unwrap();
        assert!(tick(3000).is_none());
        save("second");
        assert!(tick(4200).is_none());
        save("third");
        assert!(tick(5250).is_none() && tick(6500).is_none());
        runtime
            .lock()
            .unwrap()
            .cancellations
            .insert("interactive".into(), Arc::new(false.into()));
        assert!(tick(7000).is_none());
        runtime.lock().unwrap().cancellations.clear();
        run(tick(7100).unwrap()).unwrap();
        assert!(tick(9000).is_none());
        assert_eq!(
            recorder.inputs.take(),
            ["Daena embedding dimension probe", "third"]
        );

        let interrupted = {
            save("fourth");
            assert!(tick(10000).is_none());
            tick(12000).unwrap()
        };
        let (target, work) = interrupted;
        let service = session.core.lock().unwrap();
        let project = service.project(crate::trusted_shell()).unwrap();
        let stamp = project_stamp(project, &root).unwrap();
        let sources = collect_sources(project, &root, &stamp).unwrap();
        let reader = runtime
            .lock()
            .unwrap()
            .index
            .as_ref()
            .unwrap()
            .read_snapshot()
            .unwrap()
            .unwrap();
        assert!(stale_summary(project, &root, &stamp, reader)
            .unwrap()
            .contains("Harbour (document)"));
        import_note(project, &directory.join("note.md"));
        drop(service);
        let provider = resolve_ai_provider(&config, Some(&root), true).unwrap();
        let job = RebuildJob {
            work: &work,
            core: &core,
            root: &root,
            stamp: &stamp,
            settings: &settings,
            binding: &target.binding,
            client: &recorder,
            background: true,
        };
        assert!(apply_changes(&job, &provider, sources).is_err());
        assert!(recorder.inputs.take().is_empty());
        drop(work);
        assert!(tick(13000).is_none());
        run(tick(15000).unwrap()).unwrap();
        let inputs = recorder.inputs.take();
        assert!(inputs.iter().any(|s| s.contains("Imported harbour")));
        assert!(inputs.iter().any(|s| s == "fourth"));
        save("fifth");
        assert!(tick(16000).is_none());
        assert!(run(tick(18000).unwrap()).unwrap().reused_count >= 1);
        assert_eq!(
            recorder.inputs.take(),
            ["Daena embedding dimension probe", "fifth"]
        );
        session
            .core
            .lock()
            .unwrap()
            .project(crate::trusted_shell())
            .unwrap()
            .delete_entity(id.clone())
            .unwrap();
        assert!(tick(19000).is_none());
        assert_eq!(run(tick(21000).unwrap()).unwrap().embedded_count, 0);
        assert!(recorder.inputs.take().is_empty());
        session
            .core
            .lock()
            .unwrap()
            .project(crate::trusted_shell())
            .unwrap()
            .restore_entity(id.clone())
            .unwrap();
        assert!(tick(22000).is_none());
        run(tick(24000).unwrap()).unwrap();
        assert_eq!(
            recorder.inputs.take(),
            ["Daena embedding dimension probe", "fifth"]
        );
        save("queued");
        assert!(tick(25000).is_none());
        let mut remote = automatic.clone();
        remote.ai.project_bindings.get_mut(&root).unwrap().endpoint =
            "https://example.org/v1".into();
        settings.lock().unwrap().save(&remote).unwrap();
        assert!(tick(27000).is_none() && tick(30000).is_none());
        assert!(runtime.lock().unwrap().schedule.pending.is_none());
        settings.lock().unwrap().save(&automatic).unwrap();
        assert!(tick(31000).is_none());
        detach_project_index(&runtime);
        assert!(tick(34000).is_none());
        assert!(recorder.inputs.take().is_empty());
    }
    std::fs::remove_dir_all(directory).unwrap();
}

#[test]
fn loopback_failure_waits_for_retry_and_reports_progress_without_touching_checkpoint() {
    use std::io::{BufRead, BufReader, Read, Write};
    let listener = match std::net::TcpListener::bind(("127.0.0.1", 0)) {
        Ok(listener) => listener,
        Err(error) if error.kind() == std::io::ErrorKind::PermissionDenied => return,
        Err(error) => panic!("{error}"),
    };
    let directory = std::env::temp_dir().join(format!("ai-retry-{}", Uuid::new_v4()));
    std::fs::create_dir(&directory).unwrap();
    {
        let core = crate::new_shared_core();
        let session = crate::current_session(&core).unwrap();
        let root = {
            let mut service = session.core.lock().unwrap();
            let info = service
                .open_directory(crate::trusted_shell(), directory.join("book"))
                .unwrap();
            let project = service.project(crate::trusted_shell()).unwrap();
            project.set_ai_enabled(true).unwrap();
            let id = project
                .create_entity(daena_core::CreateEntity {
                    name: "Entry".into(),
                    entity_type: None,
                })
                .unwrap()
                .id;
            project
                .save_document(daena_core::SaveDocument {
                    entity_id: id,
                    body: (0..17).map(|i| format!("paragraph {i}\n\n")).collect(),
                    format: Some("markdown".into()),
                })
                .unwrap();
            project.flush_checkpoint("before AI").unwrap();
            info.root
        };
        let runtime = Arc::new(Mutex::new(AiRuntime::default()));
        attach_project_index(&runtime, &root);
        let settings = Arc::new(Mutex::new(SettingsStore::new(&directory)));
        let mut config = AppSettings::default();
        config.ai.project_bindings.insert(
            root.clone(),
            AiProviderSettings {
                id: "test".into(),
                endpoint: format!("http://{}/v1", listener.local_addr().unwrap()),
                model: "chat".into(),
                automatic_index: true,
                embedding_model: "v1".into(),
                capabilities: vec!["text.embed".into()],
                ..Default::default()
            },
        );
        settings.lock().unwrap().save(&config).unwrap();
        let status = runtime.clone();
        let server = std::thread::spawn(move || {
            let mut seen = Vec::new();
            for n in 0..5 {
                let (mut stream, _) = listener.accept().unwrap();
                stream
                    .set_read_timeout(Some(Duration::from_secs(5)))
                    .unwrap();
                let mut reader = BufReader::new(&mut stream);
                let mut length = 0;
                for line in reader.by_ref().lines() {
                    let line = line.unwrap().to_lowercase();
                    if line.is_empty() {
                        break;
                    }
                    if let Some(value) = line.strip_prefix("content-length: ") {
                        length = value.parse().unwrap();
                    }
                }
                let mut body = vec![0; length];
                reader.read_exact(&mut body).unwrap();
                let value: serde_json::Value = serde_json::from_slice(&body).unwrap();
                assert_eq!(value["model"], "v1");
                let inputs = value["input"].as_array().unwrap();
                if n >= 2 {
                    let message = index_status(&status).message.unwrap();
                    assert!(
                        message.contains(&format!("batch {} of 3", n - 1)),
                        "{message}"
                    );
                    seen.extend(inputs.iter().map(|s| s.as_str().unwrap().trim().to_owned()));
                }
                let code = if n == 0 { "503 Unavailable" } else { "200 OK" };
                let data = vec![serde_json::json!({"embedding":[1.0,0.0]}); inputs.len()];
                let response = serde_json::json!({"data":data}).to_string();
                write!(stream,"HTTP/1.1 {code}\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{response}",response.len()).unwrap();
            }
            seen
        });
        let start = Instant::now();
        let tick = |n| take_due_refresh(&core, &runtime, &settings, start + Duration::from_secs(n));
        assert!(tick(0).is_none());
        let (target, work) = tick(2).unwrap();
        assert!(tauri::async_runtime::block_on(run_refresh(
            core.clone(),
            settings.clone(),
            target,
            work,
            true
        ))
        .is_err());
        assert!(tick(4).is_none() && tick(20).is_none());
        assert!(runtime.lock().unwrap().schedule.failure.is_some());
        let before = current_stamp(&core, &root).unwrap();
        let checkpoint = |path: &std::path::Path| {
            fn files(path: &std::path::Path, map: &mut BTreeMap<std::path::PathBuf, Vec<u8>>) {
                for item in std::fs::read_dir(path).unwrap() {
                    let item = item.unwrap();
                    if item.file_name() == ".daena" || item.file_name() == ".git" {
                        continue;
                    }
                    if item.path().is_dir() {
                        files(&item.path(), map);
                    } else {
                        map.insert(item.path(), std::fs::read(item.path()).unwrap());
                    }
                }
            }
            let mut map = BTreeMap::new();
            files(path, &mut map);
            map
        };
        let portable = checkpoint(std::path::Path::new(&root));
        assert!(!portable.is_empty());
        let target = RefreshTarget::current(&core, &settings, &root).unwrap();
        let work = Rebuild::begin(&runtime, &root).unwrap();
        let report = tauri::async_runtime::block_on(run_refresh(
            core.clone(),
            settings.clone(),
            target,
            work,
            false,
        ))
        .unwrap();
        assert_eq!(report.embedded_count, 17);
        assert_eq!(
            server.join().unwrap(),
            (0..17)
                .map(|n| format!("paragraph {n}"))
                .collect::<Vec<_>>()
        );
        assert!(tick(23).is_none());
        assert_eq!(current_stamp(&core, &root).unwrap(), before);
        assert_eq!(portable, checkpoint(std::path::Path::new(&root)));
        assert!(runtime.lock().unwrap().schedule.failure.is_none());
        config
            .ai
            .project_bindings
            .get_mut(&root)
            .unwrap()
            .embedding_model = "v2".into();
        settings.lock().unwrap().save(&config).unwrap();
        assert!(tick(25).is_none());
        let (target, work) = tick(27).unwrap();
        cancel_rebuild(&runtime, &root).unwrap();
        assert!(tauri::async_runtime::block_on(run_refresh(
            core.clone(),
            settings.clone(),
            target,
            work,
            true
        ))
        .is_err());
        assert!(tick(30).is_none() && tick(33).is_none());
        assert_eq!(
            runtime
                .lock()
                .unwrap()
                .index
                .as_ref()
                .unwrap()
                .embedding_metadata()
                .unwrap()
                .unwrap()
                .model_id,
            "v1"
        );
    }
    std::fs::remove_dir_all(directory).unwrap();
}
