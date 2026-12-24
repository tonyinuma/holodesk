# HoloDesk · Windows x64

Vista de tareas para Windows 11 x64. Muestra juntas todas las ventanas admitidas, incluidas las minimizadas. Hasta tres paneles forman un arco 3D. Con más ventanas la vista se adapta en filas. Permite ajustar la imagen, buscar y filtrar, maximizar una ventana o colocar dos en mitades iguales y deshacer los cambios.

Si acabas de clonar el repositorio, sigue las [instrucciones de compilación](#compilación-y-comprobaciones) para generar la portable. Los ejecutables y sus huellas se generan localmente en `dist` y quedan fuera de Git. El script conserva las versiones anteriores que ya tengas en esa carpeta.

## Instalador de prueba 0.6.0

La [validación en Windows 11 Enterprise](https://github.com/tonyinuma/holodesk/actions/runs/51660424498) probó el mismo instalador x64 en una máquina temporal ARM64. Incluyó la cancelación, el uso del asistente, la retirada y la comprobación del cierre de sus procesos. El [informe de alcance y huellas](SPEC.md#windows-11-de-escritorio) indica las limitaciones de esta prueba.

El instalador para Windows 11 x64 se llama `HoloDesk-Setup.exe`. El [flujo de pruebas de Windows](https://github.com/tonyinuma/holodesk/actions/workflows/installer.yml) conserva el instalador, su SHA-256 y el informe en el paquete `HoloDesk-Windows-x64` durante 14 días si finaliza correctamente. Descargar o extraer el paquete no instala HoloDesk. Este desarrollo aún no tiene firma comercial.

| Elemento | Qué cambia |
| --- | --- |
| Archivos | Programa y desinstalador en `%LOCALAPPDATA%\Programs\HoloDesk` |
| Inicio | Un acceso directo para el usuario actual. El asistente no abre la aplicación |
| Aplicaciones instaladas | Una entrada de HoloDesk para el usuario actual |
| Inicio automático | Desmarcado por defecto. Si lo eliges, se crea el valor HoloDesk en `HKCU\Software\Microsoft\Windows\CurrentVersion\Run` |
| Preferencias | Al cambiar ajustes, la edición instalada guarda opacidad, nitidez, Cristal y atajo en `%APPDATA%\HoloDesk\config.toml`. La portable sigue sin escribir preferencias |

Antes de abrir la edición instalada, deshaz cualquier distribución que quieras revertir y cierra la portable desde su menú. Las dos usan el mismo atajo de emergencia. Abre HoloDesk desde Inicio cuando quieras usarlo. Si Windows pide elevar permisos o bloquea el ejecutable, cancela y revisa su procedencia. Mantén las protecciones de Windows activas.

Para quitarlo, cierra HoloDesk desde la bandeja y abre **Configuración → Aplicaciones → Aplicaciones instaladas → HoloDesk → Desinstalar**. El asistente ofrece conservar las preferencias por defecto o borrar el archivo reconocido. Respeta archivos de terceros y conserva las carpetas que los contienen. Si la aplicación sigue en ejecución, ciérrala normalmente y reintenta. El desinstalador no revierte distribuciones de ventanas ni limpia historiales del sistema.

## Primera prueba de la portable

1. Abre `dist\HoloDesk-Compact-Portable.exe`. Si tienes otra edición residente, deshaz primero los cambios que quieras revertir y ciérrala desde su menú. El programa empieza en la bandeja, sin mostrar ventanas ni iniciar capturas. Busca el icono de tres paneles turquesa junto al reloj o en la flecha de iconos ocultos.
2. Revisa qué aplicaciones tienes abiertas antes de compartir la pantalla. Las minimizadas muestran el nombre de la aplicación y el título. Pulsa **Ctrl+Alt+Espacio** desde otra aplicación para abrir la superposición. Windows puede mostrar el indicador de captura.
3. Repite el atajo para volver a la bandeja. Se detienen las capturas y se liberan la ventana y los recursos gráficos de la vista. Se conservan los ajustes de imagen, el atajo elegido, las exclusiones y el historial de deshacer durante la sesión. Cada apertura empieza en **Todas** y sin búsqueda.
4. Para cerrar el proceso, haz clic derecho sobre el icono y elige **Salir de HoloDesk**. También puedes usar **Ctrl+Alt+Mayús+F11** desde cualquier aplicación.

## Ajustes y menú de la bandeja

Haz clic en el engranaje superior derecho para desplegar el perfil, la opacidad, la nitidez, el modo Cristal, el atajo global y Deshacer. Debajo encontrarás las teclas y su función. Esc o un clic fuera cierran el panel sin seleccionar la ventana que queda detrás. El clic derecho en el engranaje abre el mismo menú de la bandeja.

Un clic sobre el icono de la bandeja abre la vista de ventanas. El clic derecho ofrece acceso a la demostración, los ajustes, el historial de distribución y la salida. Elige **Demostración y ajustes** para probar la opacidad y nitidez con paneles sintéticos. Los controles solo cambian las vistas previas. Volver a ejecutar la portable abre la demostración de la instancia existente. Para iniciarla directamente puedes usar `.\dist\HoloDesk-Compact-Portable.exe --demo`.

Desde el menú o pulsando **Atajo global** en el panel puedes cambiar la combinación a **Ctrl+Mayús+Espacio** o **Ctrl+Alt+F10**, o seleccionar **Sin atajo**. La salida de emergencia permanece disponible. Si una combinación está ocupada, se mantiene la anterior. Si el atajo inicial está ocupado, utiliza el menú para elegir otro. Si falta la salida de emergencia o el icono, la aplicación avisa y se cierra. Si Windows deniega el foco, se muestra la demostración sin captura. Activa esa ventana y pulsa F11.

## Buscar y filtrar

El buscador aparece al escribir con la superposición enfocada. Por ejemplo, `chrome informe` encuentra una ventana de Chrome cuyo título contiene «informe». Puedes combinar palabras en cualquier orden, sin distinguir mayúsculas ni tildes españolas. El número junto a la búsqueda indica cuántas ventanas coinciden. F5 actualiza los títulos y aplicaciones y conserva el filtro.

Pulsa **F2** o haz clic en **Perfil** dentro del engranaje para pasar al siguiente. Si no hay coincidencias, **Mostrar todas** quita el filtro y la búsqueda.

| Perfil | Qué muestra |
| --- | --- |
| Todas | Ventanas admitidas, en el orden obtenido del escritorio |
| Trabajo | Prioriza código, terminales, documentación y navegadores. Oculta ocio reconocido, como Spotify o una pestaña activa de YouTube |
| Navegadores | Navegadores reconocidos por el nombre del ejecutable |
| Comunicación | Aplicaciones de mensajería, correo y reuniones, además de páginas reconocidas por su título, como Gmail |
| Al frente | Las tres primeras ventanas admitidas al abrir o actualizar la vista. La búsqueda se limita a ese grupo |

Las reglas son locales y pueden equivocarse. Vuelve a **Todas** si falta una aplicación. Se consulta el título actual de la ventana, sin inspeccionar pestañas en segundo plano ni el contenido de documentos. Las minimizadas tienen una tarjeta sin captura. Se pueden buscar, seleccionar y restaurar al confirmar una distribución. Windows notifica las combinaciones globales registradas. La búsqueda solo recibe texto con la vista enfocada. La consulta y los datos de búsqueda se descartan al salir de la superposición.

## Organizar ventanas

1. **Maximizar una ventana.** En la vista en vivo, haz clic en el panel. También puedes seleccionarlo con las flechas y pulsar Enter. Si ya hay marcas, cancélalas antes de maximizar.
2. **Dividir la pantalla.** Usa Ctrl+clic en la ventana de la izquierda, marcada en verde, y después en la de la derecha, marcada en naranja. Pulsa Enter o el botón verde de reparto. Se usa el área de trabajo del monitor de HoloDesk, dejando espacio para la barra de tareas.
3. **Deshacer.** Al aplicar un cambio, HoloDesk vuelve a la bandeja. Haz clic derecho en el icono y elige **Deshacer distribución** o abre de nuevo la vista y pulsa **Ctrl+Z dentro de HoloDesk**. En otra aplicación, Ctrl+Z pertenece a esa aplicación. Cada acción se revierte completa, incluidas ambas ventanas de un reparto.

El historial guarda hasta diez acciones en memoria. Cerrar HoloDesk lo descarta y mantiene las ventanas en su posición actual. Deshaz los cambios antes de cerrar si quieres recuperar la distribución inicial.

Si Windows solicita permisos de administrador, cancela. La portable no requiere elevación, instalación, cuenta ni conectividad. Este ejecutable de desarrollo carece de firma comercial. Mantén activadas las protecciones de Windows.

| Control | Resultado esperado |
| --- | --- |
| Mover el puntero | La cámara gira suavemente y se ilumina el panel señalado |
| Flechas izquierda y derecha | Cambian de selección sin modificar la ventana |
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
| Ctrl+Alt+Espacio | Atajo global inicial para abrir la vista o volver a la bandeja |
| Escribir o F2 | Busca o cambia de perfil en la vista en vivo. Ambos limpian las marcas |
| Retroceso | Borra un carácter. Ctrl+Retroceso o el botón × borran toda la búsqueda |
| Tab | Selecciona el siguiente panel |
| F5 | Descarta las marcas, actualiza la lista y renueva las miniaturas |
| F8 | Excluye el panel seleccionado durante esta ejecución. Cierra y vuelve a abrir HoloDesk para restablecer la lista |
| Alt+Tab en la vista en vivo | Al perder el foco se detienen las capturas y se vuelve a la bandeja |
| Esc | Cierra Ajustes, luego borra la búsqueda si la hay y finalmente vuelve a la bandeja |
| Minimizar o botón × de la ventana | Devuelve HoloDesk a la bandeja |
| Ctrl+Q o Alt+F4 | Cierra HoloDesk cuando tiene el foco |
| Ctrl+Alt+Mayús+F11 | Salida global de emergencia, incluso en la bandeja |

Si una aplicación no acepta la mitad de la pantalla, HoloDesk intenta revertir lo que hubiera alcanzado a mover. Si una ventana se cierra, Deshacer omite esa ventana y restaura las restantes. Si una ventana está bloqueada o falta su monitor, vuelve a intentarlo cuando estén disponibles. Evita mover manualmente una ventana entre la operación y su deshacer, porque se usará el estado guardado.

El reparto ajusta la geometría de dos ventanas y no crea un grupo persistente de Windows Snap. Se recuperan tamaño, posición y estado normal, minimizado o maximizado. El foco final depende de Windows. La portable solo reside en la bandeja mientras esté ejecutándose. No hay inicio con Windows, telemetría ni escritura de preferencias. Para retirarla, elige **Salir de HoloDesk** y elimina la copia del ejecutable. Las herramientas de desarrollo se administran por separado.

## Privacidad y límites

Las imágenes permanecen en memoria local mientras la vista está activa. No se guardan, se copian al portapapeles ni se transmiten. La aplicación usa solo captura por ventana. Excluye ventanas invisibles, auxiliares, sin título, elevadas, propias, con afinidad de protección detectada y varias aplicaciones de credenciales. El filtro por nombre no cubre todos los datos sensibles dentro de navegadores u otras aplicaciones. El contenido protegido puede aparecer negro o no estar disponible.

Al minimizar una fuente, su panel pasa a ser una tarjeta. HoloDesk comprueba los cambios de estado de las ventanas listadas y elimina las cerradas. Pulsa F5 para añadir las recién abiertas. Hasta tres ventanas mantienen captura en vivo. Para las demás se intenta obtener una miniatura temporal por lotes de tres. Si falta imagen se muestra una tarjeta de espera. Una aplicación estática o suspendida puede no generar fotogramas nuevos. La captura se consulta hasta 30 veces por segundo por ventana, sin garantizar esa tasa. Se admite hasta 8,85 millones de píxeles por ventana y 8192 por eje. Las imágenes se copian de Direct3D 11 a un búfer reutilizable en RAM y se suben como texturas BGRA a DX12. Con tres ventanas la memoria y el tiempo de copia pueden ser considerables.

## Compilación y comprobaciones

El proyecto usa Rust estable x64 MSVC, las herramientas de C++ para Visual Studio y el SDK de Windows. Abre una terminal nueva de PowerShell en la raíz del proyecto tras instalar estas herramientas.

```powershell
cargo fmt --check
cargo clippy --release --locked --all-targets --all-features -j 2 -- -D warnings
.\scripts\portable.ps1
Get-FileHash -Algorithm SHA256 -LiteralPath '.\dist\HoloDesk-Compact-Portable.exe'
```

El script prueba la geometría y la navegación, compila en modo release con el runtime de MSVC integrado, verifica el arranque gráfico oculto y copia el ejecutable y su huella en `dist`. No ejecuta ningún instalador.

Para verificar los píxeles en la versión de desarrollo, ejecutar desde la raíz del proyecto. Estos comandos usan una ventana oculta. La opción de alto rendimiento solicita la GPU dedicada si está disponible.

```powershell
cargo run --release --locked --features diagnostics -j 2 -- --self-test
cargo run --release --locked --features diagnostics -j 2 -- --self-test --high-performance
```

Solo el diagnóstico de desarrollo `--self-test` escribe `target/preview.png`, `target/overlay.png`, `target/settings.png` y `target/overview.png` con imágenes sintéticas. Comprueba alfa, premultiplicación, efecto de cada ajuste y manejo con ratón y teclado. Para verificar WGC, `--test-motion` abre brevemente una fuente animada propia y cuenta cambios sin escribir imágenes. El ejemplo independiente muestra un cambio de color continuo durante 30 segundos. Con la portable en primer plano, pulsa F11 o F5 para incluirlo.

```powershell
cargo run --release --locked --features diagnostics -j 2 -- --test-motion
cargo run --release --locked --features diagnostics -j 2 -- --test-motion --high-performance
cargo run --release --locked --example motion -j 2
```

La prueba de distribución crea dos ventanas temporales propias. Comprueba maximizar, repartir y deshacer desde el estado minimizado, los filtros, las marcas, la cancelación de capturas pendientes, los tamaños visibles, el historial, el cierre de una ventana y la reversión de un fallo parcial. No enumera ni mueve las aplicaciones del usuario.

```powershell
cargo run --release --locked --features diagnostics -j 2 -- --test-layout
```

Con la portable cerrada, la prueba de bandeja registra temporalmente los atajos y el icono. Usa mensajes internos y ventanas sintéticas para verificar conflictos de atajos, recuperación del icono, sesión y limpieza. No envía pulsaciones a otras aplicaciones.

```powershell
cargo run --release --locked --features diagnostics -j 2 -- --test-tray
```

## Compilar el instalador

Usa [Inno Setup](https://jrsoftware.org/inno-setup/downloads) 6.7.4 y Rust estable para Windows x64. El comando siguiente compila y empaqueta desde las fuentes actuales sin iniciar el instalador.

```powershell
.\scripts\setup.ps1 -Rebuild -Compiler 'C:\Program Files (x86)\Inno Setup 6\ISCC.exe'
```

El ensayo completo de `installer/Test-Installation.ps1` está limitado a una máquina Windows desechable de GitHub Actions. No lo ejecutes en el equipo de trabajo. Consulta [el plan y los criterios de seguridad](SPEC.md).
