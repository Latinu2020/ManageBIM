# Reference models

A regression check on real models, from small to very large. Each model is loaded in a fresh process and measured:
elements, triangles, cloud points, loading time and the peak memory (`tests/reference_models.rs`); then the model is
opened in ManageBIM itself (`MANAGEBIM_BENCH`, its settings in a temporary folder, vsync off) and the median frame time is
measured with the camera still and while it turns around the model. The result is compared with
`baseline.json`:

- elements, triangles and points must be **equal** (a different count means a reader changed what it loads);
- loading time may grow by 1.5x (+1 s), peak memory by 1.25x, a frame by 1.5x (+2 ms) - more than that fails.

```powershell
cargo test --test reference_models -- --ignored --nocapture reference_models
```

After a change that is meant to alter a number (a reader that now keeps more elements, a faster loader), look at the
table and write the new baseline: `MB_REF_UPDATE=1` in front of the same command, then commit `baseline.json`.

The models are not in the repository (size, licences). They are read from `MB_REFERENCE_DIR` (default
`Documents\Sample`); a model that is not there is skipped. The list is `MODELS` in the test: `Block_A` (small,
in `samples/`), `Building-Architecture`, `Infra-Road`, `Snowdon Towers Sample Structural.rvt`,
`NBU_MedicalClinic` Arch (medium) and MEP, `FOJAB_Landsarkivet` (large, 177 MB), a small NWD file and three point
clouds (RCS, LAZ, E57). `BCP-FM.nwd` (1.3 GB) runs only with `MB_REF_HUGE=1`. `tools\release.ps1` runs the check
when the reference folder exists (`-SkipReference` leaves it out).

The baseline was written on the development PC (Windows, `test` profile): the times belong to that machine. On another
computer write its own baseline before comparing. A window opens for a few seconds per model: leave the PC alone while
it runs, another program on the screen or the processor changes the frame times.
