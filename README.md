# HoloDesk · Focus Portable 0.4.0

Vista de hasta tres ventanas reales por grupo en un arco 3D para Windows 11 x64. Permite ajustar la imagen, buscar y filtrar, maximizar una ventana o colocar dos en mitades iguales y deshacer los cambios.

Si acabas de clonar el repositorio, sigue las [instrucciones de compilación](#compilación-y-comprobaciones) para generar la portable. Los ejecutables y sus huellas se generan localmente en `dist` y quedan fuera de Git. El script conserva las versiones anteriores que ya tengas en esa carpeta.

## Primera prueba

Abre `dist\HoloDesk-Focus-Portable.exe`. Prueba los deslizadores inferiores sobre los paneles de demostración. La opacidad y la nitidez se aplican al conjunto de vistas previas de HoloDesk. Las aplicaciones originales conservan su apariencia. Minimiza las aplicaciones privadas que no quieras mostrar. Pulsa **F11** para iniciar la vista en vivo. Windows puede mostrar el indicador de captura.

## Buscar y filtrar

Escribe directamente con la superposición enfocada. Por ejemplo, `chrome informe` encuentra una ventana de Chrome cuyo título contiene «informe». Puedes combinar palabras en cualquier orden, sin distinguir mayúsculas ni tildes españolas. El número junto a la búsqueda indica cuántas ventanas coinciden en todos los grupos. F5 actualiza los títulos y aplicaciones y conserva el filtro.

Pulsa **F2** o haz clic en el perfil de arriba a la izquierda para pasar al siguiente.

| Perfil | Qué muestra |
| --- | --- |
| Todas | Ventanas admitidas, en el orden obtenido del escritorio |
| Trabajo | Prioriza código, terminales, documentación y navegadores. Oculta ocio reconocido, como Spotify o una pestaña activa de YouTube |
| Navegadores | Navegadores reconocidos por el nombre del ejecutable |
| Comunicación | Aplicaciones de mensajería, correo y reuniones, además de páginas reconocidas por su título, como Gmail |
| Al frente | Las tres primeras ventanas admitidas al abrir o actualizar la vista. La búsqueda se limita a ese grupo |

Las reglas son locales y pueden equivocarse. Vuelve a **Todas** si falta una aplicación. Se consulta el título actual de la ventana, sin inspeccionar pestañas en segundo plano ni el contenido de documentos. Las minimizadas se excluyen de todos los perfiles. Las pulsaciones solo se procesan dentro de HoloDesk. La consulta y los datos de búsqueda se descartan al salir de la superposición. El perfil, los ajustes visuales, las exclusiones y el historial de distribución duran hasta cerrar el programa.

## Organizar ventanas

1. **Maximizar una ventana.** En la vista en vivo, haz clic en el panel. También puedes centrarlo con las flechas y pulsar Enter. Si ya hay marcas, cancélalas antes de maximizar.
2. **Dividir la pantalla.** Usa Ctrl+clic en la ventana de la izquierda, marcada en verde, y después en la de la derecha, marcada en naranja. Puedes pasar de grupo con Tab. Pulsa Enter o el botón verde de reparto. Se usa el área de trabajo del monitor de HoloDesk, dejando espacio para la barra de tareas.
3. **Deshacer.** HoloDesk se minimiza al aplicar un cambio. Vuelve a HoloDesk desde la barra de tareas o con Alt+Tab. Pulsa el botón **Deshacer** o **Ctrl+Z dentro de HoloDesk**. En otra aplicación, Ctrl+Z pertenece a esa aplicación. Cada acción se revierte completa, incluidas ambas ventanas de un reparto.

El historial guarda hasta diez acciones en memoria. Cerrar HoloDesk lo descarta y mantiene las ventanas en su posición actual. Deshaz los cambios antes de cerrar si quieres recuperar la distribución inicial.

Si Windows solicita permisos de administrador, cancela. La portable no requiere elevación, instalación, cuenta ni conectividad. Este ejecutable de desarrollo carece de firma comercial. Mantén activadas las protecciones de Windows.

| Control | Resultado esperado |
| --- | --- |
| Mover el puntero | La cámara gira suavemente y se ilumina el panel señalado |
| Flechas izquierda y derecha | Centran un panel sin modificar la ventana |
| Clic o Enter sin marcas | Maximiza una ventana en la vista en vivo |
| Ctrl+clic o Ctrl+Espacio | Marca o desmarca una ventana. Con una marca también puedes hacer clic en la segunda |
| Enter con dos marcas | Confirma izquierda y derecha. Una marca sola no modifica nada |
| Deshacer o Ctrl+Z | Revierte la última distribución desde HoloDesk |
| Rueda o flechas arriba y abajo | Acerca o aleja la cámara dentro de los límites |
| Inicio | Vuelve al panel central y restablece el zoom |
| Arrastrar Opacidad o Ctrl+← / Ctrl+→ | Ajusta del 15 al 100 %. Empieza al 85 % |
| Arrastrar Nitidez o Ctrl+↓ / Ctrl+↑ | Ajusta del 0 al 100 %. Empieza al 35 % |
| F3 o Cristal | Hace más transparentes las zonas uniformes muy claras u oscuras y conserva el contraste en los bordes |
| F4 o Restablecer | Recupera los ajustes visuales de inicio y apaga Cristal |
| F11 | Inicia la vista real o detiene las capturas y vuelve a la demostración |
| Escribir o F2 | Busca o cambia de perfil en la vista en vivo. Ambos limpian las marcas y vuelven al primer grupo |
| Retroceso | Borra un carácter. Ctrl+Retroceso o el botón × borran toda la búsqueda |
| Tab | Pasa al siguiente grupo de hasta tres ventanas, si lo hay |
| F5 | Descarta las marcas, vuelve a buscar ventanas y regresa al primer grupo |
| F8 | Excluye el panel centrado durante esta ejecución. Cierra y vuelve a abrir HoloDesk para restablecer la lista |
| Alt+Tab | Al perder el foco, la superposición detiene las capturas y vuelve a la ventana de demostración |
| Esc | Primero borra la búsqueda si la hay. Sin búsqueda vuelve a la demostración. Desde la demostración cierra HoloDesk |
| Alt+F4 | Cierra HoloDesk cuando tiene el foco |

Si una aplicación no acepta la mitad de la pantalla, HoloDesk intenta revertir lo que hubiera alcanzado a mover. Si una ventana se cierra, Deshacer omite esa ventana y restaura las restantes. Si una ventana está minimizada, bloqueada o su monitor no está disponible, restaura la ventana o el monitor y vuelve a intentarlo. Evita mover manualmente una ventana entre la operación y su deshacer, porque se usará el estado guardado.

El reparto ajusta la geometría de dos ventanas y no crea un grupo persistente de Windows Snap. Se recuperan tamaño, posición y estado normal o maximizado. El foco final depende de Windows. No hay atajos globales, bandeja, inicio con Windows, telemetría ni escritura de preferencias. Para retirar la portable, ciérrala y elimina la copia del ejecutable. Las herramientas de desarrollo se administran por separado.

## Privacidad y límites

Las imágenes permanecen en memoria local mientras la vista está activa. No se guardan, se copian al portapapeles ni se transmiten. La aplicación usa solo captura por ventana. Excluye ventanas minimizadas, invisibles, auxiliares, sin título, elevadas, propias, con afinidad de protección detectada y varias aplicaciones de credenciales. El filtro por nombre no cubre todos los datos sensibles dentro de navegadores u otras aplicaciones. El contenido protegido puede aparecer negro o no estar disponible.

Al minimizar o cerrar una fuente, su panel muestra una espera. Pulsa F5 después de restaurarla. Una aplicación estática o suspendida puede no generar fotogramas nuevos. La captura se consulta hasta 30 veces por segundo por ventana, sin garantizar esa tasa. Se admite hasta 8,85 millones de píxeles por ventana y 8192 por eje. Las imágenes se copian de Direct3D 11 a un búfer reutilizable en RAM y se suben como texturas BGRA a DX12. Con tres ventanas la memoria y el tiempo de copia pueden ser considerables.

## Compilación y comprobaciones

El proyecto usa Rust estable x64 MSVC, las herramientas de C++ para Visual Studio y el SDK de Windows. Abre una terminal nueva de PowerShell en la raíz del proyecto tras instalar estas herramientas.

```powershell
cargo fmt --check
cargo clippy --release --locked --all-targets --all-features -j 2 -- -D warnings
.\scripts\portable.ps1
Get-FileHash -Algorithm SHA256 -LiteralPath '.\dist\HoloDesk-Focus-Portable.exe'
```

El script prueba la geometría y la navegación, compila en modo release con el runtime de MSVC integrado, verifica el arranque gráfico oculto y copia el ejecutable y su huella en `dist`. No ejecuta ningún instalador.

Para verificar los píxeles en la versión de desarrollo, ejecutar desde la raíz del proyecto. Estos comandos usan una ventana oculta. La opción de alto rendimiento solicita la GPU dedicada si está disponible.

```powershell
cargo run --release --locked --features diagnostics -j 2 -- --self-test
cargo run --release --locked --features diagnostics -j 2 -- --self-test --high-performance
```

Solo el diagnóstico de desarrollo `--self-test` escribe `target/preview.png` y `target/overlay.png` con imágenes sintéticas. Comprueba alfa, premultiplicación, efecto de cada ajuste y manejo con ratón y teclado. Para verificar WGC, `--test-motion` abre brevemente una fuente animada propia y cuenta cambios sin escribir imágenes. El ejemplo independiente muestra un cambio de color continuo durante 30 segundos. Con la portable en primer plano, pulsa F11 o F5 para incluirlo.

```powershell
cargo run --release --locked --features diagnostics -j 2 -- --test-motion
cargo run --release --locked --features diagnostics -j 2 -- --test-motion --high-performance
cargo run --release --locked --example motion -j 2
```

La prueba de distribución crea dos ventanas temporales propias. Comprueba los filtros, las marcas, la cancelación de capturas pendientes, los tamaños visibles, el historial, el cierre de una ventana y la reversión de un fallo parcial. No enumera ni mueve las aplicaciones del usuario.

```powershell
cargo run --release --locked --features diagnostics -j 2 -- --test-layout
```

Consulta [el plan y los criterios de seguridad](SPEC.md) antes de añadir el instalador.
