---
paths:
  - "src/line_reader.rs"
  - "src/usage.rs"
  - "src/calendar.rs"
  - "src/scan.rs"
  - "src/state.rs"
  - "src/worker.rs"
  - "tests/**"
---

# Datos

- Nunca acumules una línea entera: hay líneas de casi 5 MB. Todo pasa por `LineReader`.
- El desplazamiento avanza solo tras un `\n`. Una última línea sin él no se cuenta.
- `message` puede ir antes que `type`: no filtres por orden.
- Un campo con otro tipo no es una línea malformada: `Ignored` si no es `assistant`, `Unrecognized` si lo es.
- Deduplica por `message.id` dentro del fichero; una repetición suma solo la diferencia positiva.
- Tamaño y fecha con `std::fs::metadata(ruta)`, no con `DirEntry::metadata`.
- Un fichero que desaparece no resta. Uno que encoge obliga a reconstruir.
- Un fichero que falla al abrirse se omite; nunca detiene la lectura.
- Fixtures sintéticas, con la palabra centinela `texto-sintetico` donde haya texto.
