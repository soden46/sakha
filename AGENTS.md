# Sakha — Aturan untuk Agen Koding

Sakha adalah aplikasi desktop local-first: Tauri v2, Rust, SQLite, Vue + TypeScript.

## Baca sebelum mengubah kode
- `ARCHITECTURE.md` untuk struktur crate dan tanggung jawabnya
- `SCHEMA.md` untuk kontrak JSON dan DDL SQLite
- `ROADMAP.md` untuk urutan fase
- `PRD.md` untuk kebutuhan produk

Jika dokumen bertentangan atau kurang jelas, tanyakan. Jangan menebak.

## Cara kerja
- Kerjakan satu item roadmap per tugas. Jangan mengerjakan fase berikutnya.
- Buat rencana singkat dan tunggu persetujuan sebelum mengubah kode.
- Setelah selesai, jalankan pemeriksaan di bawah dan laporkan hasil sebenarnya.
- Jangan commit atau push tanpa diminta.

## Struktur
- UI: `src/`
- Tauri host: `src-tauri/src/` (command didaftarkan di `lib.rs`)
- Crate Rust: `src-tauri/crates/sakha-*`

## Konvensi
- Logika bisnis ada di crate, bukan di Tauri command.
- Tidak ada `unwrap()` atau `expect()` di luar test.
- Field JSON memakai `snake_case`.
- Perubahan schema dilakukan lewat file migrasi baru.

## Git: branch dan commit
- Sebelum mengubah kode, buat branch `<tipe>/<nama-fitur>` dari `main`.
- Pesan commit: `<tipe>/<nama-fitur>: <deskripsi singkat>`
- Tipe: `feat` (fitur), `fix` (bug), `refactor`, `docs`, `test`, `chore`.
- `nama-fitur` huruf kecil, dipisah tanda hubung, dan sama dengan nama branch.
- Contoh: `feat/koneksi-ai: tambah simpan API key ke keychain`
- Satu commit untuk satu perubahan logis. Jangan commit langsung ke `main`.

## Keamanan
- API key dan token hanya di OS Keychain (`sakha:<connection_id>`), tidak di SQLite, JSON, log, atau frontend.
- Frontend tidak diberi akses `fs` atau `shell`.
- Sebelum Phase 4 selesai, fitur agen Sakha hanya menghasilkan teks dan artifact.

## Pemeriksaan
```bash
cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check
cargo clippy --manifest-path src-tauri/Cargo.toml --workspace --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml --workspace
npm run build
```
