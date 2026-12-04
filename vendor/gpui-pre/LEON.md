# gpui-pre, vendored for Leon

This folder is the published crate [`gpui-pre` 0.3.15](https://crates.io/crates/gpui-pre/0.3.15)
(Zed's GPUI, snapshot of `zed@a36d485`), copied unchanged from the
crates.io registry, with **one line changed**. Its licence is
Apache-2.0 (`LICENSE-APACHE`, kept as published). It is not one of Leon's
crates: the workspace excludes it (`exclude` in the root `Cargo.toml`), so
`cargo fmt`, clippy, the layer check and Leon's lints never touch it.

The root `Cargo.toml` points Cargo at it:

```toml
[patch.crates-io]
gpui-pre = { path = "vendor/gpui-pre" }
```

so every crate that asks for `gpui-pre =0.3.15` (Leon's `leon-ui`, and
`gpui-pre-platform` and `gpui-component` through it) builds this copy.

## Why

Decision **I37** (`spec/decisions.md`), for the game over the interface
(**GAME-1**, `spec/features.md`). The game's ground is everything the
window shows; it reads it each frame from GPUI's last rendered frame (its
quads, glyphs, underlines and images: `crates/leon-ui/src/game/scene.rs`).
Upstream keeps the accessor to that frame, `Window::rendered_scene`, behind
its `bench-support` feature, which pulls in benchmarking crates. Before,
the game rendered the window to pixels through GPUI's `test-support`
feature (`Window::render_to_image`, about 8 ms a read, macOS only) and
scanned them for edges; reading the frame costs a few microseconds and
works wherever GPUI draws.

## The change

One line in `src/window.rs`, marked `LEON PATCH (decision I37)`:

```diff
     /// Borrows the most recently rendered frame's scene, so benchmarks can validate their
     /// output and report batch counts without cloning it.
-    #[cfg(feature = "bench-support")]
+    // LEON PATCH (decision I37): public without `bench-support`, for Leon's game (GAME-1).
     pub fn rendered_scene(&self) -> &Scene {
         &self.rendered_frame.scene
     }
```

Nothing else differs from the published crate but this file, added
(`.cargo-ok`, a marker Cargo writes when it unpacks a crate, is not
copied). Check it with:

```sh
diff -r ~/.cargo/registry/src/index.crates.io-*/gpui-pre-0.3.15 vendor/gpui-pre
```

which must show that line, `.cargo-ok` and `LEON.md` only.

## Upgrading

GPUI is upgraded on its own (P1); this copy moves with it.

1. Pick the new version `X` of `gpui-pre`, and the `gpui-pre-platform` and
   `gpui-component` versions that go with it. Bump their `=` pins in the
   root `Cargo.toml` (`[workspace.dependencies]`).
2. Get the published crate into the registry, without the patch in the
   way: comment out the `[patch.crates-io]` entry, run `cargo fetch`, then
   restore the entry.
3. Replace this folder's content with the new crate, keeping this file:

   ```sh
   cp vendor/gpui-pre/LEON.md /tmp/LEON.md
   rm -rf vendor/gpui-pre
   cp -R ~/.cargo/registry/src/index.crates.io-*/gpui-pre-X vendor/gpui-pre
   rm -f vendor/gpui-pre/.cargo-ok
   cp /tmp/LEON.md vendor/gpui-pre/LEON.md
   ```

4. Re-apply the change: in `src/window.rs`, find `pub fn rendered_scene`
   and replace the `#[cfg(feature = "bench-support")]` line above it with
   the `// LEON PATCH (decision I37): …` comment. If upstream made it
   public already, drop the patch: remove `[patch.crates-io]`, the
   `exclude` entry and this folder, and update I37's mention in
   `spec/architecture.md`. If it is gone or renamed, stop and ask (I37).
5. Check the `Scene` fields `crates/leon-ui/src/game/scene.rs` reads
   (`quads`, `monochrome_sprites`, `subpixel_sprites`, `underlines`,
   `polychrome_sprites`, their `bounds`, `content_mask`, `order`, colours,
   border widths): the game must still build, its tests pass, and its
   debug shots still outline the interface:

   ```sh
   cargo xtask ci
   cargo run --release -p leon-ui --example screenshots --features preview -- /tmp/shots game game-ground game-ground-flow game-ground-todos game-ground-settings
   ```

6. Update the version in this file's first line and diff, in
   `docs/ui-recipes.md` and in `spec/architecture.md`, then run the
   `diff -r` above against the new version.
