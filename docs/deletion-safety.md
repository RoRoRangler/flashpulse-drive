# Deletion safety

Trash resolves the parent and inspects the existing leaf without following it. The selected leaf name, including trailing whitespace, goes to Finder.

Camera cleanup requires diskutil to identify the exact mount as external or removable. Traversal uses directory descriptors and stays on the opened root's device. Candidates are regular AppleDouble and .DS_Store files, plus metadata in root-level .Spotlight-V100 and .fseventsd directories. Trash and temporary-item trees are skipped at every level.

Diagnostics keep the exclusively created file open through the probe and compare device and inode before cleanup. The identity check and unlink are separate system calls.

Physical-media acceptance remains open: verify external and internal mount classification and Finder Trash behavior using disposable entries on macOS.
