# PokeBeasts — Mod nativo en Rust (.hmod) para Minecraft Horizon

Atrapa animales de Minecraft como Pokémon con **Esferas de Captura**, súbelos de nivel en combate y dales órdenes desde una **interfaz visual 3D real** dibujada dentro de Horizon.

- **Un solo archivo `.hmod` (WebAssembly):** cero datapacks por mundo, cero instalaciones de Rust en tu PC. Funciona en cualquier mundo (nuevo o existente) y en multijugador con tu novia.

## Controles y funciones
- **Clic Derecho con una Esfera de Captura** (cerca o apuntando hasta 12 bloques): atrapa lobos, zorros, osos polares, pandas, gatos, caballos, llamas, camellos, cabras, vacas, ovejas, cerdos, gallinas, conejos, abejas, ranas, tortugas, ajolotes, loros, armadillos, sniffers y gólems (hasta **6 en tu equipo**).
- **`R`** *(o Clic Derecho en el Silbato de Órdenes)*: abre la **Interfaz Visual 3D** con tus 6 tarjetas de equipo, modelos 3D en vivo mirando tu cursor, barras de HP/XP y botones reales: **Sacar/Guardar, ⚔ Atacar, 🛡 Defender, ✋ Quieto, 💚 Curar y Liberar**.
- **`G`**: saca o guarda al instante tu animal activo.
- **`V`**: ordena **¡ATACA!** al enemigo al que estés apuntando (IA real de combate en Rust; si tu animal llega a 0 HP vuelve a salvo a su Esfera para que puedas curarlo).

## Instalación en Horizon Launcher (ambas PCs)
1. Descarga `poke_beasts.hmod` desde **GitHub Releases**.
2. Cópialo en `%APPDATA%\horizon\horizon-mods\`.
3. Agrega `mod.poke_beasts:true` en `%APPDATA%\horizon\horizon-mods.txt`.
4. Abre Horizon y juega (al entrar recibes 8 Esferas de Captura, 2 Esferas Maestras y 1 Silbato).
