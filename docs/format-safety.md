# Destructive format safety

A single format or exhaustive sweep requires an in-memory, one-use approval. Its 60-second lifetime covers starting the operation. Each sweep pass and final winner format uses the original partition identity. Fast sweeps do not obtain a format approval.

The writer checks boot topology, target identity and cancellation before unmount and again after a successful unmount. Identity includes BSD partition, size and disk UUID when available. A reused BSD partition with identical size cannot distinguish replacement media when neither partition reports a UUID. Checking the pathname immediately before process launch also leaves a device-replacement race before the formatter opens it.

The writer uses direct access when available. Otherwise it requires noninteractive sudo authorization so an administrator prompt cannot delay an already-validated write. A token issued to the renderer records a confirmation flow but cannot independently establish a human gesture in a compromised renderer.

Run cargo fmt, workspace Clippy with warnings denied, workspace tests, npm run check and npm test. Physical-media qualification remains pending.
