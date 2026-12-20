# `vx.numb.dev` — Vibemaxxer Documentation Site

Pure **ANT 17.0** static docs site (`website/`) for [Vibemaxxer](https://github.com/Whomper-Comper/Vibemaxxer), deployed to `https://vx.numb.dev`.

## Commands

```powershell
# Build static output -> website/dist/ (gitignored)
ant .\website\scripts\build.ts

# Live preview server (http://127.0.0.1:4174)
ant .\website\scripts\dev.ts

# Verify build, links & search index (no local dist clutter)
ant .\website\tests\website_test.mjs
```

## Syncing the Theme Engine

`website/engine/` is a zero-dependency synced copy of `numb-dev/packages/fmhy-ssg/`. Update it from the `numb-dev` repository with:

```powershell
ant .\scripts\sync-vx-engine.mjs
```
