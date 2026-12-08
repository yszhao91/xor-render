# xor-render

The Web showcase adds the original Khronos ToyCar model with clearcoat, fabric sheen, transmission and semantic textures. Its GLB, CC0 attribution, bounded payload and offline preparation instructions are included. The Python XSL primitive laboratory remains selectable. See the per-revision runtime receipts; earlier primitive tests do not certify this model, complete material quality, shadows or sustained performance.

[中文](README.md) · English

Shared Rust scene contracts and a wgpu renderer for native and browser applications. The host owns authoring documents, assets and output targets. The renderer prepares resources, encodes drawing and participates in one shared frame; it does not require the Xor editor or xor-ui.

**Experimental 0.1 API.** This is not a stable API, a complete cross-platform certification, an AAA quality claim or a crates.io release. [GitHub](https://github.com/yszhao91/xor-render) and [Pages](https://yszhao91.github.io/xor-render/) are separate delivery channels: source availability, successful builds, deployment and actual browser rendering are checked separately.

## Capabilities and ownership

The independent repository is a multi-package rendering engine workspace. RCMG owns shared math/geometry/spatial algorithms; `xor-gpu` owns devices and shared submissions; `xor-xsl` owns the common IR/compiler; `xor-asset` owns import/Cook/Ready materials; `xor-job` owns CPU execution. Production scene pipelines, residency, passes and diagnostics currently live behind `xor-render`. The renderer does not depend on the UI or editor. Further extraction must follow real ownership and lifetime boundaries rather than create forwarding crates.

The production PSO chain is author source → shared IR/artifact → material asset → device/layout contract → demand → budgeted candidate → GPU validation → publication → shared-frame consumption → retirement. Shader artifacts, in-device PSO reuse and driver pipeline caches are distinct. The historical `ShaderCache` only records CPU source entries; it does not compile or retain GPU pipelines. wgpu 29's native `PipelineCache` is implemented only for Vulkan, not browser WebGPU.

The revised studio demo connects the original HDR importer, IBL, Python XSL, PBR and real Scene program diagnostics. Compile receipts, GPU submissions, image correctness and device performance remain separate acceptance steps. An example is evidence of its tested path, not a certification of the whole engine.

The browser catalog now groups 19 executable examples into camera parameters, geometry/helpers, materials/models, lighting, three XSL programs, PSO reuse/retirement, and AA comparisons. Its default uses built-in PBR full-surface sample shading with 4× MSAA and the existing FXAA; library/project defaults remain disabled. Removing all render references retires a program, so restoring it prepares PSOs again. The planned independent camera-controls package has not been implemented; the browser now adapts pointer orbit, wheel/pinch zoom, keyboard and reset to the original Rust camera parameters. Independent material grids and normal/clearcoat/transmission comparisons use the production BSDF. See the [Web example contract](examples/web_scene/README.md) for inputs, finite quality measurements and outstanding limits.

| Entry | Responsibility | Scope limit |
| --- | --- | --- |
| `canvas` / `canvas_scene` | View requests, cameras, objects, lights, materials and scene contracts | A data field does not prove a GPU effect is implemented |
| `canvas_wgpu` | Scene resources, pipelines and actual GPU drawing | Device limits and material/scene contracts still apply |
| `xor-gpu` | Device identity, error scopes, shared frame submission and invalidation | All participants must use the same real context |
| Compute / Graphics / Fullscreen / Scene Post | Their own asynchronous prepare, plan and encode paths | The basic scene demo does not certify these paths |
| Render graph / pipeline | Dependencies and frame plans | CPU plans are not evidence of executed GPU passes |
| `xor-xsl` / `xor-asset` | Shared material compilation and asset import/Cook ownership | Browser Fetch, workers and storage remain host integrations |

## Repository and native example

Finite local acceptance on 2026-12-05: 1,852 library tests passed, with 491 existing ignored tests retained; three compiler contracts, six shared-scene contracts and five completion/cancellation contracts passed. Actual Chrome checks covered HDR/IBL readiness, XSL image changes and rejected-source preservation, nine parameter/style groups and 64 consecutive submissions after executing the copied JS. Warm optional Scene PSO creation was zero. Native Vulkan also rendered the shared input. Complex models/textures, shadows, sustained performance and full GPU/quality coverage remain open; independent CI/deployment results belong to their exact commits.

Use Rust 1.94 or later and wgpu 29. The independent repository is a workspace: the renderer is in `crates/xor-render`, with its public infrastructure and controlled upstream patches beside it. RCMG dependencies use one pinned Git revision. Copying only the renderer subdirectory is not a distribution.

For native Linux builds, CI uses Ubuntu 24.04 with the development libraries below. Other distributions need equivalent packages; running the renderer also needs a usable graphics driver/backend:

```sh
sudo apt-get install -y libfontconfig1-dev libwayland-dev libxkbcommon-dev
```

Run from the independent repository root:

```sh
cargo run -p xor-render --example minimal_scene --features wgpu-backend -- scene.ppm
```

The example draws a metallic cube, a rough sphere, a ground plane and a directional light through the real renderer, then reads back a PPM image. Existing output files are not overwritten. It downloads no models and contains no G1/UDS assets. Lengths are metres; the example near/far planes are 0.05 m and 100 m.

See the [native host](examples/minimal_scene/host.rs), [native instructions](examples/minimal_scene/README.md) and [WebGPU example](examples/web_scene/README.md).

For a sibling application:

```toml
[dependencies]
xor-render = { path = "../xor-render/crates/xor-render", features = ["wgpu-backend"] }
xor-gpu = { path = "../xor-render/crates/xor-gpu" }
wgpu = "29.0"

[patch.crates-io]
naga = { path = "../xor-render/vendor/naga" }
naga_oil = { path = "../xor-render/vendor/naga_oil" }
winit = { path = "../xor-render/vendor/winit" }
```

For Git consumption, use the published full `rev` and copy the exact application-root patches from `EXPORT.md`. Patches in a dependency's own manifest do not propagate to its consumers. Renderer, UI and direct infrastructure dependencies must use the same xor-render revision and the same RCMG revision. Mixing path and Git sources creates distinct Rust types and device identities. `SOURCES.json` records the audited source and generated manifests; unpublished crates.io dependencies are not substituted.

## Integration and features

1. Create the optional surface with `GpuInstance`; obtain the shared adapter/device/queue through `GpuContext::request_owned`.
2. Prepare `WgpuCanvasRenderer::try_with_context_async` during initialization, recovery or resource changes, and retain it.
3. Create a shared frame with `context.create_frame_encoder`; pass `WgpuCanvasAttachments` and `RenderCanvasRequest` to `render_frame_async`.
4. Submit the successful frame once with `context.submit_frame(frame.finish())`; the window host then presents the surface.
5. Discard a cancelled/failed frame. Do not concurrently call one renderer or submit a partial frame.

With xor-ui, its `render_with_external_typed_async` host owns steps 3–4. The external callback only encodes: it must not submit or present again. The full Rust preparation snippet is in the [Chinese API guide](README.md#rust-最小接线), and the host source above is the executable reference.

| Feature | Scope |
| --- | --- |
| Default (empty) | CPU scene, asset and frame planning contracts; no automatic GPU initialization |
| `wgpu-backend` | wgpu renderer and shared GPU interfaces |
| `web` | The same renderer with the browser example's JS boundary |
| `gpu-diagnostics` | Device diagnostics and verification entry points |
| `bundled-dxc` | Explicit DXC integration for Xor-controlled packaging; not required by ordinary examples |

Native synchronous wrappers wait on the same asynchronous validation owner. Browser applications must use asynchronous entry points; blocking legacy paths explicitly reject Web use. Publish candidate resources only after error-scope completion and device-validity checks.

## WebAssembly and JavaScript

Rust browser hosts use the same Rust API and `wasm32-unknown-unknown`. The example provides a **limited JS binding**, not an automatic binding of the entire renderer:

```sh
rustup target add wasm32-unknown-unknown
cargo install wasm-bindgen-cli --version 0.2.118 --locked
cargo build -p xor-render --example web_scene --features web --target wasm32-unknown-unknown
wasm-bindgen target/wasm32-unknown-unknown/debug/examples/web_scene.wasm --target web --out-dir crates/xor-render/examples/web_scene/pkg
python -m http.server 8080 --directory crates/xor-render/examples/web_scene
```

Match the CLI to the lockfile (currently 0.2.118); adjust the artifact path if using an existing `CARGO_TARGET_DIR`. Use localhost or HTTPS, not `file://`. A real WebGPU device is required; there is no silent WebGL fallback.

```javascript
import init, { create_scene } from "./pkg/web_scene.js";
await init();
const scene = await create_scene(document.querySelector("canvas"));
scene.configure(new Float32Array([30, 20, 8, 0.25, 0.7, 0.65, 0, 1500, 45, 50]), "shaded");
console.log(scene.capabilities());
await scene.render(960, 540);
```

Configuration order: camera azimuth/elevation in degrees, distance in metres, two objects' roughness/metalness, illuminance in lux, and sun azimuth/elevation in degrees. Render dimensions are physical pixels; await renders sequentially. The example README describes available modes, rejected inputs and recovery.

## Documentation, verification and limits

After generating the real browser package:

```sh
cargo doc --no-deps -p xor-render --features wgpu-backend
python scripts/build_site.py --output _site
python -m http.server 8080 --directory _site
```

The exporter supplies the site builder and Pages workflow. The builder does not run Cargo or wasm-bindgen and requires the actual package and `target/doc/xor_render/index.html`. Use a new output directory. Demos are under `demos/`, API docs under `api/xor_render/`; relative resources support the `/xor-render/` project path. Repository Pages must use GitHub Actions. A successful workflow is not browser-interaction evidence.

Existing finite native GPU readbacks and nine browser parameter/mode groups are described in the example README. They do not establish quantitative native/Web image equivalence, all materials/postprocessing, device recovery, large-scene performance or full platform coverage. WebGPU feature/format limits are checked against the real adapter. Native Naga IR is not submitted directly in the browser; materials use the existing XSL owner's WGSL output.

On 2026-12-04, six explicitly executed Vulkan device-loss tests passed on Intel UHD and RTX 3070 Laptop: four Scene contracts, one Compute contract and one [Fullscreen contract](src/canvas_wgpu/compute/gpu_tests/fullscreen/async_loss.rs). They check candidate rejection, retained resources, budget refunds and error priority. They do not certify recovery onto a new device, image quality or performance. Ignored GPU tests only count when explicitly executed.

The host supplies browser IO and persistence. Persistent Cook reuse requires `XOR_ASSET_DEPENDENCY_LOCK` pointing to the **final application's** actual Cargo.lock. Without configuration, import can run but does not persistently reuse the affected built-in Cook results; invalid configuration is an error.

Contributions should include the commit, backend, device/driver, minimal scene, original failure and measurement method. Reuse existing owners and run affected tests and strict Clippy. In Xor, inspect actual target capacity and reuse the main build directory with `CARGO_INCREMENTAL=0`.

Licensed under [MIT](LICENSE-MIT) or [Apache-2.0](LICENSE-APACHE). See [third-party notices](THIRD_PARTY_NOTICES.md). These licenses do not grant rights to external G1, UDS or private assets.
