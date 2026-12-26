<p align="center">
  <img src="assets/sapphire-logo.jpg" alt="Sapphire Logo" width="180" />
</p>

<h1 align="center">Sapphire (<code>.sph</code>)</h1>

<p align="center">
  <strong>Un lenguaje de programación moderno, rápido y súper fácil de aprender.</strong><br/>
  La claridad de <strong>Rust</strong>, la expresividad de <strong>Ruby</strong> y la fluidez de pipelines — construido desde cero en Rust sin dependencias externas.
</p>

<p align="center">
  <img src="https://img.shields.io/badge/version-0.1.0-blue.svg" alt="Version 0.1.0" />
  <img src="https://img.shields.io/badge/license-MIT-green.svg" alt="MIT License" />
  <img src="https://img.shields.io/badge/built%20with-Rust-orange.svg" alt="Built with Rust" />
  <img src="https://img.shields.io/badge/dependencies-0-brightgreen.svg" alt="Zero Dependencies" />
</p>

<p align="center">
  🌐 <a href="https://ghost-2424.github.io/sapphire-lang/"><strong>Probar Sapphire en vivo en el Playground Web</strong></a>
</p>

---

## ¿Por qué Sapphire? — Ventajas del lenguaje

Sapphire fue diseñado con una misión clara: **que programar se sienta natural desde el día uno**, sin sacrificar estructura ni herramientas modernas cuando tus proyectos crecen.

1. **Súper fácil para principiantes**
   - Sin puntos y comas obligatorios (`;`), sin boilerplate innecesario y sin sintaxis intimidante.
   - Comandos directos e intuitivos como `say("Hola mundo")` y `ask("¿Cómo te llamas?")`.
   - Tipos opcionales: empieza escribiendo libremente y agrega tipos solo cuando los necesites.

2. **Errores claros en español que te enseñan**
   - En lugar de mensajes crípticos en inglés, Sapphire señala exactamente la línea, la columna y te da una pista práctica en español de cómo arreglarlo.

3. **Expresividad estilo Ruby + seguridad estilo Rust**
   - Interpolación limpia de texto: `"Hola, #{nombre}!"`.
   - Métodos encadenables y expresivos en números, textos y listas (`.times`, `.map`, `.filter`, `.upcase`, `.join`).
   - Operador pipeline (`|>`) para leer transformaciones de datos de izquierda a derecha.
   - `struct`, `impl`, `enum`, `match`, `Option`, `Result` y operador `?` listos cuando quieras construir software más grande.

4. **Rápido, ligero y con cero dependencias**
   - Compilado a un único binario nativo en **Rust** con `0` crates externos: instala y corre en segundos en cualquier máquina.

5. **REPL interactivo con tutorial incluido**
   - Abre la consola de Sapphire y escribe `:tutorial` para aprender paso a paso sin salir de la terminal.

---

## Primer vistazo

```sapphire
// Tu primer programa en Sapphire (examples/principiante.sph)
let nombre = "Alex"
say("¡Hola, #{nombre}! Bienvenido a Sapphire 💎")

let numeros = [1, 2, 3, 4, 5]
let dobles = numeros |> map(|x| x * 2) |> filter(|x| x > 4)
say("Dobles mayores que 4: #{dobles}")

3.times(|i| {
    say("Paso #{i + 1} listo")
})
```

### Estructuras y `match` cuando tu proyecto crece

```sapphire
struct Jugador {
    nombre,
    vida,
}

impl Jugador {
    fn recibir_dano(self, cantidad) {
        self.vida - cantidad
    }
}

enum Estado {
    Activo,
    Pausado,
}

let estado = Estado::Activo
match estado {
    Estado::Activo => say("El juego está corriendo"),
    Estado::Pausado => say("En pausa"),
}
```

---

## Instalación rápida

Necesitas [Rust / Cargo](https://rustup.rs/) instalado:

```bash
git clone https://github.com/ghost-2424/sapphire-lang.git
cd sapphire-lang
cargo build --release
```

El binario queda listo en `./target/release/sapphire`.

### Uso básico

```bash
# Ejecutar un archivo .sph
./target/release/sapphire run examples/principiante.sph

# Revisar sintaxis sin ejecutar
./target/release/sapphire check examples/hello.sph

# Abrir el modo interactivo (REPL) y probar :tutorial
./target/release/sapphire repl
```

---

## Qué puedes construir con Sapphire

- **Herramientas de consola (CLI)** y automatización de tareas diarias.
- **Prototipos de juegos** de texto, RPGs y motores de reglas (mira `examples/rpg_combat.sph`).
- **Procesamiento de datos y scripts** usando pipelines (`|>`) y listas.
- **Proyectos educativos** para aprender lógica de programación sin barreras.

---

## Ejemplos incluidos

- `examples/principiante.sph` — Recorrido guiado para empezar desde cero.
- `examples/hello.sph` — Variables, funciones e interpolación.
- `examples/rpg_combat.sph` — Simulación de combate con `struct`, `impl` y `enum`.
- `examples/algorithms.sph` — Recursividad, listas y algoritmos clásicos.

---

## Contribuir

¡Las contribuciones son bienvenidas! Lee [CONTRIBUTING.md](CONTRIBUTING.md) para ver cómo correr `cargo test` y enviar tu primer Pull Request.

## Licencia

Distribuido bajo licencia **MIT**. Consulta [LICENSE](LICENSE) para más detalles.
