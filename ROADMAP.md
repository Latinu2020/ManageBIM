# ManageBIM roadmap

What is planned next. What is already done is in the [changelog](CHANGELOG.md); the features are described in the [README](README.md).
Priorities change with user feedback: bug reports and requests are welcome in [GitHub Issues](https://github.com/Latinu2020/ManageBIM/issues).

## Current release - 0.30.20

Very large models open (simplified in memory while they are read, every element and property kept), Navisworks **Send selection**,
streamed point clouds with contour dots in the 2D View and Multi-view, markups and issues as flags on the Clash Map,
a Dashboard comparison with the previous clash run, a cleaner top bar and File menu.

## Next

1. **Very large models**
   - Properties kept on disk and loaded on demand (they are most of the memory of a huge model).
   - Progressive loading: the large elements appear first, the detail fills in.
   - Level of detail by zone for models that are far beyond the memory (out-of-core display), with instancing of repeated elements.
   - Better simplification for the biggest elements (edge collapse instead of clustering) and a limit setting in Settings.
2. **Point clouds**
   - Streaming decimation to the density that is displayed, for scans of 100 million points and more.
   - Contour points in 2D with a choice of the slab thickness and a hidden-line-free projection of the whole scan.
3. **Coordinates far from the origin** — check every reader and the camera, picking, section and clash maths for models placed millions of metres from 0,0,0.
4. **Coordination**
   - Create an issue from a clash with its recommendation, image and coordinates, and send it to BCF / ACC (needs an ACC account for testing).
   - Clash-run comparison in more places (reports, Clash Detective).
5. **Releases**
   - Code signing of the installer (needs a certificate).
   - A faster release pipeline: cached OpenCascade build, Windows installer published first.
   - Automatic performance checks on three reference models at every release.

## Not planned

Features that need a service to run (cloud accounts, subscriptions) and anything that would send model data away from the computer without an explicit action.
