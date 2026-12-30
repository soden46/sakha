# Kolaborator Sakha

## Tim

| Nama | Peran |
| :--- | :--- |
| Syarif | Pemilik proyek & maintainer |

## Cara Berkontribusi

1. Buka issue untuk bug atau usulan fitur sebelum mengerjakan perubahan besar.
2. Buat branch dari `main`: `feat/<nama>`, `fix/<nama>`, atau `docs/<nama>`.
3. Format pesan commit: `<tipe>/<nama-fitur>: <deskripsi>`, sama dengan nama branch. Contoh: `fix/retry-429: perbaiki jeda backoff`.
4. Sebelum membuka pull request, pastikan perintah ini lolos:

```bash
cargo fmt --manifest-path src-tauri/Cargo.toml --all -- --check
cargo clippy --manifest-path src-tauri/Cargo.toml --workspace --all-targets -- -D warnings
cargo test --manifest-path src-tauri/Cargo.toml --workspace
npm run build
```

5. Jelaskan apa yang berubah, alasannya, dan cara mengujinya.

## Aturan Keamanan

- Jangan commit API key, token, `.env`, atau `sakha.db`.
- Perubahan pada `sakha-policy` wajib disertai test dan direview maintainer.

## Lisensi

Kontribusi ke proyek ini dirilis di bawah [MIT License](LICENSE.md).
