# Publishing 0.4.25 beta

English | [Russian](PUBLISHING.ru.md)

Use the sanitized source tree as the repository root. The full development folder
contains old builds, machine reports and user data; it is not a publication source.
Public files are selected by an explicit allowlist.

1. Review README, the MIT LICENSE, PRIVACY and the compatibility matrix. Keep the
   **beta / Pre-release** designation.
2. Upload the prepared `source` tree, including `.github` and `.gitignore`. Exclude
   neighboring working and test directories. English is the default documentation
   language; keep Russian translations in separate `.ru.md` files.
3. Check CI for the commit to be tagged. The initial
   [GitHub CI run](https://github.com/vaulthunt3r/BlackoutNet/actions/runs/48135709191)
   passed on 8 December 2026. Software CI does not replace hardware testing.
4. Prepare a release with tag `v0.4.25` and title `BlackoutNet 0.4.25 beta`.
   Use the English `RELEASE_NOTES.md` and select **Pre-release**. Link the separate
   Russian release notes instead of putting both languages in the main description.
5. Attach Setup, Portable ZIP, Source ZIP and SHA256SUMS from the prepared release
   directory. Verify the hashes immediately before publishing. Keep large EXE/ZIP
   files in Release assets rather than committing them to the source repository.

Do not attach `data`, `checks`, QR codes, raw diagnostics, `.tools`, `target`,
`node_modules`, WebView caches or old archives. The public application packages were
rebuilt on 8 December with remapped Rust paths; their hashes differ from the private
6 December packages. Documentation-only changes to the source archive require a
new source ZIP hash and checksum manifest, not a rebuild of unchanged binaries.

The matrix describes a narrow test setup and historical application versions.
Do not replace it with claims of universal Wi-Fi compatibility or comprehensive
Windows testing. Intel battery interruptions must not be described as fixed.

A prepared draft is not a published release. Verify the final tag, Pre-release
label, downloadable assets and checksums on GitHub after publication.
