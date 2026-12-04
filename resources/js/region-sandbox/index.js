import * as THREE from 'three';
import { createWorld, createChunkContent, FEATURE_COLORS, TERRAIN_COLOR, TERRAIN_GREEN } from './scene.js';
import { createChunkLabels } from './labels.js';
import { createControls } from './controls.js';
import { createAsciiPass } from './ascii-pass.js';
import { createChunkBeacons } from './beacons.js';
import { EVENT_DEFAULTS, groupByLocation, projectEventToCorridor } from './events.js';
import { chunkWorld, pathPoints, projectPointToS, geoToWorld } from './projection.js';
import { createEasterEggs, hitTestEggs } from './easter-eggs.js';
import { createFireworks } from './fireworks.js';

/** Maps a layer name to its handle key on createChunkContent's `handles`. */
const LAYER_HANDLE = {
    'road-major': 'roadMajor',
    'road-sub': 'roadSub',
    'water-river': 'waterRiver',
    'water-stream': 'waterStream',
    'water-area': 'waterArea',
};

/** All tunable layers (feature handles + terrain) and base THREE.Color instances for glow. */
const FEATURE_LAYERS = Object.keys(LAYER_HANDLE);
const GLOW_LAYERS = [...FEATURE_LAYERS, 'terrain'];
const LAYER_BASE = Object.fromEntries(
    Object.entries(FEATURE_COLORS).map(([name, hex]) => [name, new THREE.Color(hex)]),
);
const TERRAIN_BASE = new THREE.Color(TERRAIN_COLOR);
const GREEN_BASE = new THREE.Color(TERRAIN_GREEN);

/** Real WebGL capability probe (a truthy global is not enough). */
function webglOk() {
    try {
        const c = document.createElement('canvas');
        return !!(c.getContext('webgl2') || c.getContext('webgl'));
    } catch {
        return false;
    }
}

/** Show the static fallback image inside the panel frame. */
function showFallback(root) {
    root.style.setProperty('--fallback-img', `url("${root.dataset.fallback}")`);
    root.setAttribute('data-unsupported', '');
}

export async function mountRegionSandbox(root) {
    const canvas = root.querySelector('.region-canvas');
    if (!webglOk()) {
        showFallback(root);
        return;
    }

    try {
        const base = root.dataset.assets;
        const manifest = await fetch(`${base}/corridor/manifest.json`).then((r) => r.json());

        const EGGS = [
            { id: 'marcy', name: 'Mt Marcy', lat: 44.1126, lng: -73.9237, hue: 0.33 }, // green
            { id: 'montauk', name: 'Montauk Point', lat: 41.0715, lng: -71.8576, hue: 0.58 }, // cyan
        ];

        // Events are an optional overlay, fetched in the BACKGROUND (below) so a slow or
        // unreachable endpoint never blocks the map from rendering. Beacons attach to their
        // chunks as soon as the fetch resolves (or when a chunk loads, whichever is later).
        const eventsEndpoint = root.dataset.eventsEndpoint;
        const reduceMotion = window.matchMedia('(prefers-reduced-motion: reduce)').matches;
        const eventThresholds = { ...EVENT_DEFAULTS };
        let eventsVisible = true;
        // chunkIndex -> array of {…event, x, z} in chunk-local [0,1]; populated when events load.
        const eventsByChunk = new Map();

        const projection = manifest.projection;
        const worldPath = pathPoints(manifest.path.waypoints, projection);
        // Per-chunk world placement + arc-length position along the path.
        const chunkWorlds = manifest.chunks.map((c) => chunkWorld(c.bbox, projection));
        const chunkS = chunkWorlds.map((w) => projectPointToS({ x: w.x, z: w.z }, worldPath));
        const chunkCount = manifest.chunks.length;

        const scene = new THREE.Scene();
        const { key, ambient, stdMaterial, elevMaterial, worldGroup } = createWorld(scene);

        const fireworks = createFireworks(worldGroup, { reduceMotion });
        // Eggs are placed when their containing chunk loads (need its heightmap); kept here.
        const eggManagers = []; // { update(camera,w,h,relief,hoveredId), hitMeshes, items }
        const eggHitMeshes = [];
        const placedEggs = new Set(); // eggs persist across chunk eviction; place each once
        let hoveredEggId = null; // set by the canvas pointermove raycast below
        let hoveredBeaconKey = null; // hovering a beacon previews its sparkles ("close-by")
        const hoverRay = new THREE.Raycaster();

        const labelsEl = root.querySelector('.region-labels');

        const renderer = new THREE.WebGLRenderer({ canvas, antialias: true });

        // Grid is square-ish per chunk (256 x 94); camera aspect comes from the canvas at resize.
        const camera = new THREE.PerspectiveCamera(45, 1, 0.01, 100);
        const controls = createControls(camera, canvas);
        controls.setPath(worldPath);
        // Open framed on the Capital Region (Albany), as before.
        const albany = geoToWorld(-73.7562, 42.6526, projection);
        controls.setS(projectPointToS(albany, worldPath));
        const ascii = createAsciiPass(renderer, scene, camera);

        // Current control state shared across all chunks; new chunks inherit it on load.
        const settings = {
            relief: 0.3,
            light: 1.6,
            elevationOn: false,
            layers: {
                'road-major': true,
                'road-sub': true,
                'water-river': true,
                'water-stream': false, // streams hidden by default (declutter)
                'water-area': true,
                terrain: true,
            },
            layerGlow: {
                'road-major': 1,
                'road-sub': 0.4,
                'water-river': 0.6,
                'water-stream': 1,
                'water-area': 1,
                terrain: 1,
            },
        };
        // Geometry bakes RELIEF (0.35); worldGroup.scale.y maps that to the chosen relief.
        worldGroup.scale.y = settings.relief / 0.35;

        /** index -> { content, labels, beacons } */
        const loaded = new Map();
        const loading = new Set();

        /** Apply current layer visibility (from settings) to a chunk's content. */
        const applyLayers = (content) => {
            content.terrain.visible = settings.layers.terrain;
            for (const [name, handleKey] of Object.entries(LAYER_HANDLE)) {
                const h = content.handles[handleKey];
                if (h) {
                    h.visible = settings.layers[name];
                }
            }
        };

        /** Apply current per-feature glow (color * glow) to a chunk's feature handles. */
        const applyLayerGlow = (content) => {
            for (const name of FEATURE_LAYERS) {
                const h = content.handles[LAYER_HANDLE[name]];
                if (h) {
                    h.material.color.copy(LAYER_BASE[name]).multiplyScalar(settings.layerGlow[name]);
                }
            }
        };

        /** Terrain glow tints the shared terrain materials (std + elevation). */
        const applyTerrainGlow = () => {
            const g = settings.layerGlow.terrain;
            stdMaterial.color.copy(TERRAIN_BASE).multiplyScalar(g);
            elevMaterial.uniforms.uGreen.value.copy(GREEN_BASE).multiplyScalar(g);
        };

        // Build + attach a chunk's event beacons (idempotent). Called when a chunk loads and
        // again when the background events fetch resolves, so beacons appear whichever finishes
        // last. Uses the heightmap kept on the loaded entry.
        const attachBeacons = (i) => {
            const entry = loaded.get(i);
            if (!entry || entry.beacons) {
                return;
            }
            const chunkEvents = eventsByChunk.get(i);
            if (!chunkEvents || chunkEvents.length === 0) {
                return;
            }
            const beacons = createChunkBeacons(labelsEl, entry.heightmap, groupByLocation(chunkEvents), {
                world: chunkWorlds[i],
                thresholds: eventThresholds,
                getNowMs: () => Date.now(),
                reduceMotion,
            });
            beacons.group.visible = eventsVisible;
            worldGroup.add(beacons.group);
            entry.beacons = beacons;
        };

        async function loadChunk(i) {
            if (i < 0 || i >= chunkCount) {
                return;
            }
            if (loaded.has(i) || loading.has(i)) {
                return;
            }
            loading.add(i);
            try {
                const meta = manifest.chunks[i];
                const chunk = await fetch(`${base}/corridor/${meta.file}`).then((r) => r.json());
                // A concurrent caller may have finished first.
                if (loaded.has(i)) {
                    return;
                }

                const world = chunkWorlds[i];
                const content = createChunkContent(chunk.heightmap, chunk.features, {
                    stdMaterial,
                    elevMaterial,
                    width: world.w,
                    depth: world.d,
                    useElev: settings.elevationOn,
                });
                content.group.position.set(world.x, 0, world.z);
                applyLayers(content);
                applyLayerGlow(content);
                worldGroup.add(content.group);

                const labels = createChunkLabels(labelsEl, chunk.heightmap, chunk.cities, {
                    width: world.w,
                    depth: world.d,
                    worldX: world.x,
                    worldZ: world.z,
                });

                for (const egg of EGGS) {
                    const p = projectEventToCorridor({ lat: egg.lat, lng: egg.lng }, manifest);
                    if (!p || p.chunkIndex !== i) {
                        continue;
                    }
                    if (placedEggs.has(egg.id)) {
                        continue;
                    } // eggs persist; don't re-create on reload
                    placedEggs.add(egg.id);
                    const mgr = createEasterEggs(
                        worldGroup,
                        [
                            {
                                id: egg.id,
                                name: egg.name,
                                x: world.x,
                                z: world.z,
                                w: world.w,
                                d: world.d,
                                localX: p.x,
                                localZ: p.z,
                                heightmap: chunk.heightmap,
                                hue: egg.hue,
                            },
                        ],
                        { thresholds: eventThresholds, labelsEl },
                    );
                    eggManagers.push(mgr);
                    eggHitMeshes.push(...mgr.hitMeshes);
                }

                // Terrain + labels render immediately; beacons attach now if events are already
                // loaded, otherwise when the background fetch resolves (heightmap kept for that).
                loaded.set(i, { content, labels, beacons: null, heightmap: chunk.heightmap });
                attachBeacons(i);
            } catch (err) {
                console.error(`[region-sandbox] failed to load chunk ${i}`, err);
            } finally {
                loading.delete(i);
            }
        }

        // Free a chunk's geometry/materials/DOM (terrain + features + labels + beacons).
        // Easter eggs live on worldGroup (not the chunk group) and persist.
        const evictChunk = (i) => {
            const entry = loaded.get(i);
            if (!entry) {
                return;
            }
            worldGroup.remove(entry.content.group);
            entry.content.dispose();
            entry.labels.destroy();
            if (entry.beacons) {
                worldGroup.remove(entry.beacons.group);
                entry.beacons.dispose();
            }
            loaded.delete(i);
        };

        const stream = () => {
            const s = controls.getS();
            let nearest = 0,
                best = Infinity;
            for (let i = 0; i < chunkCount; i++) {
                const d = Math.abs(chunkS[i] - s);
                if (d < best) {
                    best = d;
                    nearest = i;
                }
            }
            for (let i = nearest - 1; i <= nearest + 2; i++) {
                void loadChunk(i);
            }
            // Evict chunks outside a slightly wider keep-window so resident memory stays
            // bounded (~6 chunks) no matter how far you pan — terrain+feature geometry is heavy.
            const toEvict = [];
            for (const i of loaded.keys()) {
                if (i < nearest - 2 || i > nearest + 3) {
                    toEvict.push(i);
                }
            }
            for (const i of toEvict) {
                evictChunk(i);
            }
        };

        stream();

        // Background events load — never blocks the map. On resolve, bucket events per chunk
        // and attach beacons to any already-loaded chunks (future chunks attach on load).
        if (eventsEndpoint) {
            fetch(eventsEndpoint)
                .then((r) => (r.ok ? r.json() : []))
                .then((raw) => {
                    for (const e of raw) {
                        const ev = {
                            slug: e.slug,
                            title: e.title,
                            location: e.location,
                            url: e.url,
                            lat: e.lat,
                            lng: e.lng,
                            startsAtMs: Date.parse(e.starts_at),
                        };
                        const p = projectEventToCorridor(ev, manifest);
                        if (!p) {
                            console.warn(`[region-sandbox] event "${ev.title}" outside corridor bbox — skipped`);
                            continue;
                        }
                        if (!eventsByChunk.has(p.chunkIndex)) {
                            eventsByChunk.set(p.chunkIndex, []);
                        }
                        eventsByChunk.get(p.chunkIndex).push({ ...ev, x: p.x, z: p.z });
                    }
                    for (const i of loaded.keys()) {
                        attachBeacons(i);
                    }
                })
                .catch((err) => console.warn('[region-sandbox] events fetch failed; rendering without markers', err));
        }

        const resize = () => {
            const w = canvas.clientWidth,
                h = canvas.clientHeight;
            renderer.setSize(w, h, false);
            const isSmall = window.matchMedia('(max-width: 640px)').matches;
            renderer.setPixelRatio(isSmall ? 1 : Math.min(window.devicePixelRatio, 2));
            camera.aspect = w / h;
            camera.updateProjectionMatrix();
            ascii.resize(w, h);
        };
        resize();
        window.addEventListener('resize', resize);

        let raf = 0;
        const tick = () => {
            raf = requestAnimationFrame(tick);
            controls.update();
            stream();
            const w = canvas.clientWidth,
                h = canvas.clientHeight;
            for (const { labels, beacons } of loaded.values()) {
                labels.update(camera, w, h, settings.relief);
                if (beacons) {
                    beacons.update(camera, w, h, settings.relief, hoveredBeaconKey);
                }
            }
            for (const mgr of eggManagers) {
                mgr.update(camera, w, h, settings.relief, hoveredEggId);
            }
            fireworks.update(1 / 60);
            ascii.render();
        };
        tick();

        // Hover: raycast on move so the egg's name label shows (and the cursor hints clickable).
        canvas.addEventListener('pointermove', (e) => {
            const rect = canvas.getBoundingClientRect();
            const ndc = {
                x: ((e.clientX - rect.left) / rect.width) * 2 - 1,
                y: -(((e.clientY - rect.top) / rect.height) * 2 - 1),
            };
            hoveredEggId = hitTestEggs(ndc, camera, eggHitMeshes);
            // Beacon hover (previews sparkles); only when events are shown. Hit-volumes are
            // gathered from currently-loaded chunks so eviction never leaves stale references.
            hoveredBeaconKey = null;
            if (eventsVisible) {
                const beaconHits = [];
                for (const { beacons } of loaded.values()) {
                    if (beacons) {
                        beaconHits.push(...beacons.hitMeshes);
                    }
                }
                if (beaconHits.length) {
                    hoverRay.setFromCamera(ndc, camera);
                    const bHit = hoverRay.intersectObjects(beaconHits, false);
                    hoveredBeaconKey = bHit.length ? bHit[0].object.userData.beaconKey : null;
                }
            }
            canvas.style.cursor = hoveredEggId || hoveredBeaconKey ? 'pointer' : '';
        });

        // Easter-egg clicks: a pointerup that didn't drag → raycast against egg hit meshes.
        let downX = 0,
            downY = 0,
            downT = 0;
        canvas.addEventListener('pointerdown', (e) => {
            downX = e.clientX;
            downY = e.clientY;
            downT = performance.now();
        });
        canvas.addEventListener('pointerup', (e) => {
            const moved = Math.hypot(e.clientX - downX, e.clientY - downY);
            if (moved > 6 || performance.now() - downT > 500) {
                return;
            } // a drag, not a click
            const rect = canvas.getBoundingClientRect();
            const ndc = {
                x: ((e.clientX - rect.left) / rect.width) * 2 - 1,
                y: -(((e.clientY - rect.top) / rect.height) * 2 - 1),
            };
            const id = hitTestEggs(ndc, camera, eggHitMeshes);
            if (!id) {
                return;
            }
            const egg = EGGS.find((g) => g.id === id);
            const mgr = eggManagers.find((m) => m.hitMeshes.some((h) => h.userData.eggId === id));
            const target = mgr && mgr.items.find((it) => it.hit.userData.eggId === id);
            if (egg && target) {
                const baseY = target.baseNh * 0.35 * (settings.relief / 0.35);
                fireworks.spawn({ x: target.wx, y: baseY + eventThresholds.easterEggSize, z: target.wz }, egg.hue);
            }
        });

        // teardown on visibility loss
        const vis = new IntersectionObserver(
            ([e]) => {
                if (e.isIntersecting && !raf) tick();
                else if (!e.isIntersecting && raf) {
                    cancelAnimationFrame(raf);
                    raf = 0;
                }
            },
            { threshold: 0 },
        );
        vis.observe(root);

        const api = {
            setRelief(v) {
                settings.relief = v;
                worldGroup.scale.y = v / 0.35;
            },
            setGlow: ascii.setGlow,
            setCell: ascii.setCell,
            setLight(v) {
                settings.light = v;
                key.intensity = v;
                ambient.intensity = v * 0.156;
            },
            setRadius: controls.setRadius,
            setTilt: controls.setTilt,
            setOrbitSpeed: controls.setOrbitSpeed,
            setMono: ascii.setMono,
            setElevation(on) {
                settings.elevationOn = on;
                ascii.setElevation(on);
                for (const { content } of loaded.values()) {
                    content.terrain.material = on ? elevMaterial : stdMaterial;
                }
            },
            setBandCount(n) {
                elevMaterial.uniforms.uBands.value = n;
            },
            setBandCurve(g) {
                elevMaterial.uniforms.uCurve.value = g;
            },
            setLayer(name, on) {
                if (!(name in settings.layers)) {
                    return;
                }
                settings.layers[name] = on;
                for (const { content } of loaded.values()) {
                    if (name === 'terrain') {
                        content.terrain.visible = on;
                    } else {
                        const h = content.handles[LAYER_HANDLE[name]];
                        if (h) {
                            h.visible = on;
                        }
                    }
                }
            },
            setLayerGlow(name, v) {
                if (!(name in settings.layerGlow)) {
                    return;
                }
                settings.layerGlow[name] = v;
                if (name === 'terrain') {
                    applyTerrainGlow();
                } else {
                    for (const { content } of loaded.values()) {
                        applyLayerGlow(content);
                    }
                }
            },
            setEventsVisible(on) {
                eventsVisible = on;
                for (const { beacons } of loaded.values()) {
                    if (beacons) {
                        beacons.group.visible = on;
                    }
                }
            },
            setMarkerHorizon(v) {
                eventThresholds.markerHorizon = v;
            },
            setLabelHorizon(v) {
                eventThresholds.labelHorizon = v;
            },
            setSparkleHorizon(v) {
                eventThresholds.sparkleHorizon = v;
            },
            setSparkleIntensity(v) {
                eventThresholds.sparkleIntensity = v;
            },
            setSparkleSize(v) {
                eventThresholds.sparkleSize = v;
            },
            setSparkleSpeed(v) {
                eventThresholds.sparkleSpeed = v;
            },
            setSparkleVolume(v) {
                eventThresholds.sparkleVolume = v;
            },
            setBeaconHeight(v) {
                eventThresholds.beaconMaxHeight = v;
            },
            setBeaconGlow(v) {
                eventThresholds.beaconGlow = v;
            },
            setBeaconGradient(v) {
                eventThresholds.beaconGradient = v;
            },
            setBeaconHue(v) {
                eventThresholds.beaconHue = v;
            },
            setBeaconSaturation(v) {
                eventThresholds.beaconSaturation = v;
            },
            setBeaconCone(on) {
                eventThresholds.beaconCone = on;
            },
            setEasterEggSize(v) {
                eventThresholds.easterEggSize = v;
            },
            getValues() {
                const a = ascii.getValues();
                const c = controls.getValues();
                const glow = {};
                for (const name of GLOW_LAYERS) {
                    glow[`glow-${name}`] = settings.layerGlow[name];
                }
                return {
                    relief: settings.relief,
                    glow: a.glow,
                    cell: a.cell,
                    light: settings.light,
                    radius: c.radius,
                    tilt: c.tiltDeg,
                    orbitSpeed: c.orbitSpeed,
                    mono: a.mono,
                    elevation: settings.elevationOn,
                    bandCount: elevMaterial.uniforms.uBands.value,
                    bandCurve: elevMaterial.uniforms.uCurve.value,
                    'road-major': settings.layers['road-major'],
                    'road-sub': settings.layers['road-sub'],
                    'water-river': settings.layers['water-river'],
                    'water-stream': settings.layers['water-stream'],
                    'water-area': settings.layers['water-area'],
                    terrain: settings.layers.terrain,
                    events: eventsVisible,
                    markerHorizon: eventThresholds.markerHorizon,
                    labelHorizon: eventThresholds.labelHorizon,
                    sparkleHorizon: eventThresholds.sparkleHorizon,
                    sparkleIntensity: eventThresholds.sparkleIntensity,
                    sparkleSize: eventThresholds.sparkleSize,
                    sparkleSpeed: eventThresholds.sparkleSpeed,
                    sparkleVolume: eventThresholds.sparkleVolume,
                    beaconHeight: eventThresholds.beaconMaxHeight,
                    beaconGlow: eventThresholds.beaconGlow,
                    beaconGradient: eventThresholds.beaconGradient,
                    beaconHue: eventThresholds.beaconHue,
                    beaconSaturation: eventThresholds.beaconSaturation,
                    beaconCone: eventThresholds.beaconCone,
                    easterEggSize: eventThresholds.easterEggSize,
                    ...glow,
                };
            },
        };
        return api;
    } catch (err) {
        console.error('[region-sandbox] init failed', err);
        showFallback(root);
    }
}
