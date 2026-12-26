# Contribuir a Sapphire

¡Gracias por ayudar a hacer crecer **Sapphire**!

## Cómo empezar
1. Haz fork del repositorio y clónalo en tu equipo.
2. Ejecuta las pruebas para verificar que todo compila limpio:
   ```bash
   cargo test
   ```
3. Prueba los ejemplos:
   ```bash
   cargo run -- run examples/principiante.sph
   ```

## Qué tipo de contribuciones buscamos
- Nuevos módulos de librería estándar (`fs`, `json`, `http`, `math`).
- Mejoras en los mensajes de error amigables en español.
- Más ejemplos para principiantes en `examples/`.
- Reportes de bugs y pruebas adicionales en `tests/`.

## Reglas simples
- Mantén el proyecto con `0 warnings` (`cargo test` y `cargo build --release` en verde).
- Prioriza la simplicidad y la claridad para personas que están aprendiendo a programar.
