# sora-browser

Orchestration for Sora: the [`Browser`] owns tabs and the active tab, a [`Tab`]
owns a page, and the [`Engine`] trait is the boundary the app drives.

Keeping `Engine` here (dependency inversion) lets a native Sora engine, Servo or
Blitz sit behind the same interface without the app noticing.