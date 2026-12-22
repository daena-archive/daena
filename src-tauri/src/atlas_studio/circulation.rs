//! Exercise the Tauri tile protocol with two independent terrain sessions.
use super::*;
use daena_physical::engine::{generate, Settings, WorldPreset};
use std::sync::mpsc;

fn exercise_panes(n: u32) {
    let root = std::env::temp_dir().join(format!("daena-panes-{}", Uuid::new_v4()));
    let core = crate::new_shared_core();
    let session = crate::current_session(&core).unwrap();
    let mut service = session.core.lock().unwrap();
    let project = service
        .open_directory(crate::trusted_shell(), &root)
        .unwrap()
        .root;
    let store = service.project(crate::trusted_shell()).unwrap();
    // Finish generating both sources before retaining either terrain.
    let maps = [WorldPreset::Earthlike, WorldPreset::Shattered].map(|preset| {
        let settings = Settings::from_parts(
            831_429,
            preset,
            n,
            daena_physical::DEFAULT_RADIUS_METRES,
            0,
            daena_physical::planetary::PlanetaryConfiguration::earth_like(),
        );
        let world = generate(settings, &mut daena_physical::NoopProgress).unwrap();
        store
            .accept_physical_map(
                preset.as_str().into(),
                world.source().to_vec(),
                world.generation().unwrap().clone(),
                None,
            )
            .unwrap()
            .entity
            .id
    });
    drop(service);
    let studio = Arc::new(Mutex::new(AtlasStudioManager::default()));
    let open = |index: usize, month: Option<u8>, offset_years| {
        let start = Instant::now();
        let mut request = AtlasStudioSessionRequestV1::iteration_1(&maps[index]);
        request.schema_version = daena_atlas::request::TERRAIN_SELECTION_VERSION;
        request.active_layer_ids = vec!["wind".into(), "ocean-currents".into()];
        request.style_id = daena_atlas::style::IMAGERY_STYLE_ID.into();
        request.season_month = month.map(|m| m.try_into().unwrap());
        request.offset_years = offset_years;
        let service = session.core.lock().unwrap();
        let store = service.project(crate::trusted_shell()).unwrap();
        let capture = capture_studio_session(store, request).unwrap();
        let generation = crate::physical_generation_for_map(store, &maps[index]).unwrap();
        drop(service);
        let snapshot = capture.snapshot;
        let key = TerrainKey::from_snapshot(&project, &snapshot).unwrap();
        let cached = studio.lock().unwrap().terrain(&key);
        let (t, vectors) = cached.unwrap_or_else(|| {
            prepare_studio_terrain(
                &studio,
                key,
                snapshot.source_bytes,
                &generation,
                offset_years,
            )
            .unwrap()
        });
        let token = studio
            .lock()
            .unwrap()
            .insert(StudioSession {
                token: Uuid::new_v4().to_string(),
                project_id: project.clone(),
                map_entity_id: maps[index].clone(),
                body: SessionBody::Terrain {
                    terrain: Arc::new(
                        t.for_month(capture.scene.season_month)
                            .with_layers(&capture.scene.active_layer_ids),
                    ),
                    vectors,
                    style: TerrainStyle::Imagery,
                },
                scene: capture.scene,
                physical_identity: snapshot.identity,
                captured_content_generation: snapshot.content_generation,
                device_scale: index as u32 + 1,
                cancel: Arc::default(),
                last_used: Instant::now(),
                style_id: capture.session.style_id,
                offset_years,
                time_kind: capture.session.time_kind,
                authored_year: None,
                overlays: Arc::new(snapshot.overlays),
                tile_cache: BTreeMap::new(),
                tile_cache_bytes: 0,
            })
            .unwrap();
        println!(
            "open {n} pane={index} month={month:?} epoch={offset_years} {:?}",
            start.elapsed()
        );
        token
    };
    let fetch = |token: &str, path: &str| {
        let request = tauri::http::Request::get(format!("atlas-studio://localhost/{token}/{path}"))
            .body(Vec::new())
            .unwrap();
        protocol_response(&studio, &core, &request, "main")
    };
    let pan = |token: &str, scale| {
        let mut wind = Vec::new();
        for z in [2, 5, 8, 10, 12] {
            let width = 1 << z;
            for x in [width - 1, 0, 1] {
                for layer in [
                    "wind.json",
                    "ocean-currents.json",
                    &format!("png?scale={scale}"),
                ] {
                    let path = format!("{z}/{x}/{}.{layer}", width / 2);
                    let tile = fetch(token, &path);
                    assert_eq!(tile.status(), 200, "{path}");
                    if layer == "wind.json" && x == 0 && z == 2 {
                        wind = tile.into_body();
                    }
                }
            }
        }
        wind
    };
    let a = open(0, None, 0);
    let b = open(1, Some(4), 0);
    let (annual, summer) = std::thread::scope(|scope| {
        let first = scope.spawn(|| pan(&a, 1));
        let second = pan(&b, 2);
        (first.join().unwrap(), second)
    });
    let wind = "2/0/2.wind.json";
    assert_ne!(annual, summer);
    assert_eq!(fetch(&a, wind).body(), &annual);
    let winter = open(0, Some(10), 0);
    assert_eq!(fetch(&a, wind).status(), 404);
    assert_ne!(fetch(&winter, wind).body(), &annual);
    let past = open(0, Some(10), -8000);
    assert_eq!(fetch(&winter, wind).status(), 404);
    assert_eq!(fetch(&past, wind).status(), 200);
    assert_eq!(fetch(&b, wind).body(), &summer);
    {
        let manager = studio.lock().unwrap();
        for pane in manager.sessions.values() {
            assert!(pane.tile_cache_bytes <= MAX_TILE_CACHE_BYTES);
            assert!(pane.tile_cache.len() <= MAX_TILE_CACHE_ENTRIES);
        }
    }

    // Saturate the vector queue. A closed pane must release its own
    // pending request even while the other pane still owns every slot.
    let gate = studio.lock().unwrap().vector_gate.clone();
    let slots: Vec<_> = (0..MAX_CONCURRENT_VECTOR_RENDERS)
        .map(|_| {
            gate.acquire(false, MAX_CONCURRENT_VECTOR_RENDERS, &CancelFlag::default())
                .unwrap()
        })
        .collect();
    let owners = Arc::strong_count(&gate);
    let (tx, rx) = mpsc::channel();
    std::thread::scope(|scope| {
        scope.spawn(|| {
            let response = fetch(&past, "3/7/3.ocean-currents.json");
            tx.send(response.status()).ok();
        });
        let deadline = Instant::now() + Duration::from_secs(3);
        while Arc::strong_count(&gate) == owners && Instant::now() < deadline {
            std::thread::yield_now();
        }
        let queued = Arc::strong_count(&gate) > owners;
        let start = Instant::now();
        studio.lock().unwrap().close(&past);
        let result = rx.recv_timeout(Duration::from_millis(100));
        println!(
            "queued cancellation {:?} after {:?}",
            result,
            start.elapsed()
        );
        drop(slots);
        assert!(queued);
        assert_eq!(result.unwrap(), 404);
    });
    assert_eq!(fetch(&b, wind).body(), &summer);
    // In the release profile, also close a pane while a current tile
    // is rendering. The job takes its own reference to the session's
    // seasonal terrain only after admission and session revalidation.
    if n >= 512 {
        let terrain = {
            let manager = studio.lock().unwrap();
            let SessionBody::Terrain { terrain, .. } = &manager.sessions[&b].body else {
                unreachable!()
            };
            Arc::downgrade(terrain)
        };
        let owners = terrain.strong_count();
        std::thread::scope(|scope| {
            let active = scope.spawn(|| fetch(&b, "0/0/0.ocean-currents.json").status());
            while terrain.strong_count() == owners && !active.is_finished() {
                std::thread::yield_now();
            }
            assert!(terrain.strong_count() > owners, "missed active render");
            let start = Instant::now();
            studio.lock().unwrap().close(&b);
            let status = active.join().unwrap();
            let elapsed = start.elapsed();
            println!("active cancellation {status} after {elapsed:?}");
            assert_eq!(status, 409);
            assert!(elapsed < Duration::from_millis(100));
        });
    }
    studio.lock().unwrap().cancel_all();
    drop(session);
    drop(core);
    std::fs::remove_dir_all(root).unwrap();
}

#[test]
fn independent_flow_panes_cancel_queued_tiles_on_close() {
    exercise_panes(64);
}

#[test]
#[ignore = "run in a fresh process to measure two Studio panes"]
fn circulation_pane_profile() {
    let n = std::env::var("ATLAS_N").map_or(512, |v| v.parse().unwrap());
    exercise_panes(n);
}
