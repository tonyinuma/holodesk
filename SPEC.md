# HoloDesk · Especificación de desarrollo seguro

HoloDesk muestra una vista de tareas en primera persona sobre el escritorio de Windows. El usuario puede explorar un arco de ventanas, elegir una para maximizarla o dos para distribuirlas en mitades y volver al escritorio. El usuario conserva el control de cuándo se abre y se cierra.

**Orden de entrega obligatorio.** Se conservan las ediciones portables. Solo tras validar el instalador en un entorno desechable y obtener la autorización del usuario podrá instalarse `HoloDesk-Setup.exe` en su Windows. Los comandos de desarrollo y empaquetado locales nunca inician el instalador.

## Fase 6 · Instalador por usuario 0.6.0

La característica de Cargo `installed` activa las preferencias y separa el identificador de instancia de la portable. La edición instalada guarda el atajo, la opacidad, la nitidez y el modo Cristal únicamente cuando cambian. Se valida el formato y el rango antes de leer preferencias. El programa deja intacto un archivo sin cabecera de HoloDesk, corrupto, enlazado o cambiado desde su lectura. El historial de ventanas y el texto de búsqueda siguen siendo temporales.

El asistente usa Inno Setup 6.7.4 en modo por usuario. Valida la ruta fija y los archivos existentes antes de escribir. El registro de desinstalación en HKCU identifica el producto `TonyInuma.HoloDesk` y conserva las huellas del ejecutable y del acceso de Inicio. Una entrada de inicio automático solo se retira si la creó HoloDesk y sigue apuntando a la ruta exacta. Se bloquea una instalación sobre una carpeta ajena o un ejecutable cambiado. Si el programa sigue abierto, se pide que el usuario lo cierre normalmente. La edición portable tiene un identificador distinto y se deja en ejecución.

El ensayo automatizado exige un ejecutor Windows de GitHub Actions, la rama principal, el repositorio correcto y un perfil sin rastros previos del producto. No recibe credenciales del usuario ni usa su escritorio. Verifica la descarga de Inno Setup mediante SHA-256 y firma del editor. Solo después de superar las pruebas se guarda el instalador, su huella y el informe. La prueba de actualización usa el mismo ejecutable con una versión de paquete anterior simulada. El bloqueo de instancia se ensaya con el mismo mutex que abre la aplicación. El instalador de desarrollo no está firmado.

### Windows 11 de escritorio

La [ejecución 51660424498](https://github.com/tonyinuma/holodesk/actions/runs/51660424498) de la revisión `7f3c0d6` superó 48 comprobaciones en Windows 11 Enterprise, compilación 26200, ARM64. Usó el instalador x64 original de la ejecución 51536568160 y comprobó las dos huellas indicadas abajo. El ensayo rechaza un sistema de servidor, un perfil con instalaciones previas de HoloDesk o un paquete que no coincide.

Se probó cancelar el asistente, instalar con las opciones predeterminadas y desinstalar con confirmación. La automatización se limita a los botones de los procesos iniciados por la prueba. Comprueba el cierre de la copia temporal del desinstalador tras aceptar su último aviso. En modo silencioso se probó el inicio opcional, su retirada al reinstalar y las opciones de conservación y borrado de preferencias. Se mantuvo un archivo ajeno y se compararon las entradas de inicio de terceros, el entorno de usuario y los ajustes de escritorio y Explorador.

La prueba usó la compatibilidad x64 de Windows 11 ARM64. La ejecución gráfica de HoloDesk y el comportamiento con una instancia real abierta en Windows 11 x64 quedan fuera de esta comprobación. El flujo usa el paquete original mientras se conserve en GitHub Actions. Una versión nueva requiere sustituir la referencia y verificar de nuevo las huellas.

### Resultado de la validación aislada

La [ejecución 51536568160](https://github.com/tonyinuma/holodesk/actions/runs/51536568160) de la revisión `c10da09` completó 18 pruebas unitarias de la edición instalada y 53 comprobaciones del paquete en Windows Server 2025, imagen `win25-vs2026 20261213.340.1`. La comprobación inicial de reinstalación detectó un fallo al desmarcar el inicio automático. La corrección verifica la propiedad antes de renovar la inscripción y vuelve a comparar el valor antes de eliminarlo.

Se probó en modo silencioso la instalación limpia, actualización simulada, reinstalación, cancelación por bloqueo, inicio opcional, conservación y eliminación de preferencias y desinstalación. Se rechazaron una carpeta ajena, una ruta alternativa, una unión de directorios y un acceso de Inicio preexistente. Los valores de inicio de terceros, el entorno del usuario y las opciones del escritorio comparadas se mantuvieron. Se comprobó que una copia de control fuera de la carpeta de instalación quedó intacta. Los resultados se limitan a los elementos medidos en esa máquina.

| Archivo de esa ejecución | SHA-256 |
| --- | --- |
| HoloDesk-Setup.exe | `76E8A9C6AAE93C7C03D82DEDF1EF510D6F0E8C63D93E1D3A845E44F109B1BA54` |
| HoloDesk.exe | `00AB7AB01908CB2AB4A43C0B2DA664549DC097562B77C81EAFC3D0264E75F6CC` |

## Fase 5.1 · Vista compacta portable 0.5.1

Esta fase se probó con `dist\HoloDesk-Compact-Portable.exe` (0.5.1). Al abrir, el perfil **Todas** muestra las ventanas admitidas y un engranaje arriba a la derecha. Al hacer clic se despliegan los ajustes y una guía breve de teclas. El primer clic fuera del panel solo lo cierra. El clic derecho en el engranaje invoca el menú nativo de la bandeja. La búsqueda aparece al escribir. Esc cierra los ajustes, luego borra la consulta y finalmente vuelve a la bandeja.

Hasta tres ventanas forman un arco. A partir de cuatro, las tarjetas se organizan en filas. Tab recorre los resultados. La aplicación adquiere miniaturas temporales por lotes y mantiene hasta tres capturas simultáneas. Las miniaturas se descartan al salir de la vista. Las minimizadas se identifican por aplicación y título, sin abrirlas ni iniciar su captura. Solo una acción confirmada puede restaurarlas. El historial conserva su estado anterior para deshacer. Siguen vigentes las exclusiones de privacidad y de ventanas auxiliares.

Las pruebas de esta edición incluyeron una escena de cinco paneles en Intel y NVIDIA, maximizar y repartir una ventana minimizada y deshacer ambos cambios. Explorer reconoció el icono. Se comprobó con ratón el menú desde el engranaje, el cambio a Ctrl+Alt+F10 y la vuelta a Ctrl+Alt+Espacio. Ambos atajos abrieron la vista desde otra aplicación. La prueba local mostró cuatro resultados, uno minimizado, y recuperó **Todas** tras cerrar con **Navegadores** activo. En la prueba manual, el usuario confirmó que el clic derecho en el icono junto al reloj abrió el menú y que Ctrl+Alt+Espacio aparecía marcado.

## Fase 5 · Bandeja portable 0.5.0

La versión 0.5 se prueba con `dist\HoloDesk-Tray-Portable.exe`. El instalador sigue pendiente de aprobación. La ejecución manual abre una única instancia por sesión de Windows con una ventana auxiliar invisible para los mensajes de la bandeja. Un segundo arranque solicita la demostración a la instancia existente. La opción `--demo` permite abrirla desde el inicio.

El icono se registra con [Shell_NotifyIconW](https://learn.microsoft.com/en-us/windows/win32/api/shellapi/nf-shellapi-shell_notifyiconw) y se vuelve a registrar al recibir `TaskbarCreated` si desapareció. El menú ofrece vista en vivo, demostración y ajustes, deshacer, elección de atajo y cierre total. Si falla la creación del icono o la combinación de emergencia, HoloDesk avisa y termina.

Se usa [RegisterHotKey](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-registerhotkey) con supresión de repeticiones. Ctrl+Alt+Espacio alterna entre la bandeja y la vista en vivo. Se puede elegir Ctrl+Mayús+Espacio, Ctrl+Alt+F10 o desactivar el atajo de apertura durante la sesión. Se comprueba el nuevo registro antes de soltar el anterior. La salida global Ctrl+Alt+Mayús+F11 sigue activa con cualquier elección y no depende de la cámara. El cierre normal retira el icono y libera ambos registros.

Esc sin consulta, minimizar, cerrar la ventana, perder el foco en la superposición o completar una distribución devuelve HoloDesk a la bandeja. Se destruyen la vista y el renderizador, se detienen las capturas y se descartan la búsqueda y las marcas. La sesión conserva únicamente preferencias, exclusiones e historial de distribución. Si Windows deniega el primer plano, HoloDesk deja visible una demostración sin capturas y propone F11. El bucle de eventos espera mensajes en reposo.

En la prueba local se activó la vista desde la demo de la 0.4 usando el atajo global. Se verificaron tres capturas simultáneas, el regreso a la bandeja, el cierre de emergencia, la reutilización de la instancia, F11 y Esc. Tras regresar a la bandeja, durante 60 segundos se midieron 44 MiB de memoria residente máxima, sin incremento medible de tiempo de CPU y con 12 muestras de GPU a 0 %. Las mediciones corresponden a este equipo. El diagnóstico temporal verificó el registro del icono en Explorer, su reposición simulada, el tratamiento de conflictos, la conservación de ajustes y la liberación de atajos. La prueba del menú con ratón se completó en la 0.5.1. Siguen pendientes un reinicio real de Explorer y la suspensión del equipo.

## Estado de la fase 4

La edición 0.4 se distribuye como `dist\HoloDesk-Focus-Portable.exe`, independiente de las tres anteriores. El control de apariencia afecta a las vistas previas de toda la escena. Se aplica en la GPU con opacidad inicial del 85 % y nitidez del 35 %. Los deslizadores y Ctrl+flechas ajustan los valores y F4 recupera los predeterminados. El modo Cristal con F3 atenúa las superficies uniformes muy oscuras o claras según la luminancia y el contraste local. Los controles y las marcas de selección conservan su legibilidad. Las texturas en vivo usan filtrado trilineal con hasta tres niveles reducidos adicionales, regenerados en la GPU cuando llega un nuevo fotograma.

Al abrir F11 o pulsar F5 se comprueban los permisos y exclusiones antes de crear un índice temporal en memoria. Se usa solo el título de la ventana, limitado a 1023 unidades UTF-16, y el nombre base del proceso. La consulta acepta hasta 80 caracteres. Ni el título de HoloDesk ni el historial de distribución incluyen la consulta o los títulos ajenos. Perder el foco o cerrar la vista descarta el índice, la búsqueda y cualquier inicio de captura pendiente.

F2 alterna entre Todas, Trabajo, Navegadores, Comunicación y Al frente. Se aplican reglas locales por ejecutable y, en navegadores, por título. Al frente se limita a las tres primeras ventanas admitidas al actualizar. En la 0.4 se omitían de inmediato todas las minimizadas, sin registrar tiempos de actividad. La portable no guarda preferencias ni lee un archivo de perfiles.

Cambiar el filtro o editar la consulta limpia las marcas. Si cambia el grupo visible, se liberan sus capturas antes de iniciar otras. La lista se filtra al escribir y el reinicio se aplaza 125 ms para agrupar pulsaciones consecutivas. No hay capturas para una búsqueda vacía de resultados. Se conservan grupos de hasta tres paneles y Tab permite recorrer más coincidencias. F8 excluye e Inicio centra, dejando libres las letras para buscar. Esc borra primero la consulta. F11 permite volver directamente a la demostración.

Se probaron opacidad, nitidez, cristal, controles y captura en movimiento en Intel UHD y NVIDIA RTX 4050. La prueba de escritorio mostró tres ventanas simultáneas, una al filtrar navegadores y ninguna al buscar un término sin coincidencias. Las pruebas de distribución se hicieron con dos ventanas temporales propias. Quedan pendientes las mediciones prolongadas con varias fuentes en movimiento, las pruebas con distintos monitores y el ajuste de legibilidad según las aplicaciones del usuario.

## Estado de la fase 3

La versión 0.3 maximiza con clic o Enter en un panel en vivo sin marcas. Ctrl+clic y Ctrl+Espacio asignan izquierda y derecha en orden y mantienen las marcas al cambiar de grupo. Con dos marcas se confirma con Enter o con el botón de reparto. F5 limpia la selección. Esc cancela la vista en vivo y devuelve al usuario a la demostración. No se cambian las ventanas al navegar o cancelar.

Antes de actuar se detiene la captura, se comprueban identidad, permisos, capacidad de respuesta y tamaño ajustable y se guardan los estados originales. El reparto utiliza el área de trabajo del monitor que muestra HoloDesk y corrige los bordes invisibles de DWM. Se verifica la geometría visible con una tolerancia de dos píxeles. Si la aplicación rechaza el tamaño, se intenta revertir toda la operación.

Tras aplicar, HoloDesk se minimiza. Se vuelve desde la barra de tareas o con Alt+Tab. El botón Deshacer y Ctrl+Z actúan localmente y recuperan hasta diez operaciones en orden inverso. Solo se conservan en memoria los identificadores y estados de colocación, sin títulos ni capturas en el historial. Se omiten ventanas desaparecidas. Los fallos temporales quedan disponibles para reintento. Se descarta el historial al salir. No se garantiza restaurar agrupaciones nativas de Snap, el orden de apilamiento ni el foco.

Las pruebas con dos ventanas propias confirmaron ambas mitades de 960 × 1020 píxeles sobre un área útil de 1920 × 1020, la maximización, cancelación, dos pasos de deshacer, la recuperación tras un fallo simulado y el cierre de una ventana. Queda por validar en hardware con varios monitores, escalas distintas y desconexión física.

## Estado de la fase 2

La versión 0.2 comienza con imágenes sintéticas. F11 inicia la captura por ventana para el grupo visible. Tab cambia de grupo, F5 actualiza y X excluye la ventana seleccionada en memoria. Cerrar, volver a la demostración, perder el foco o cambiar de grupo finaliza las sesiones anteriores y libera las texturas. Ninguna acción organiza las ventanas originales.

La implementación usa el crate `windows` 0.58 y Windows.Graphics.Capture en un hilo MTA con Direct3D 11. Selecciona el adaptador por fabricante y modelo del renderizador. El hilo devuelve un único lote reutilizable de hasta tres fotogramas BGRA, con copia temporal en RAM. La presentación sigue en DX12. Queda por evaluar la transferencia directa por GPU, perfiles de consumo con tres fuentes en movimiento y pruebas interactivas de varios monitores, DPI, HDR, suspensión y contenido protegido.

## Límites de seguridad

- Ejecutar como usuario estándar. Sin solicitudes de elevación de HoloDesk, servicios, tareas programadas, controladores, inyección de código, sustitución de Explorer ni cambios en el shell, la seguridad, los monitores o los escritorios virtuales. Usar únicamente las API públicas del sistema. Respetar denegaciones de acceso y ventanas protegidas o elevadas.
- La aplicación no realiza conexiones de red, actualizaciones automáticas ni telemetría. Las dependencias se descargan durante el desarrollo. Los instaladores de Rust, MSVC y el SDK son independientes y pueden requerir elevación. Nunca se incluyen ni se desinstalan desde HoloDesk.
- La versión portable se inicia manualmente. Desde la 0.5 permanece en la bandeja hasta abrir la vista. No escribe configuración, registros, accesos directos, claves del registro ni archivos de captura. No se inicia con Windows. La configuración portable vive en memoria. Los diagnósticos de desarrollo se compilan aparte y usan únicamente imágenes sintéticas.
- Vista superpuesta opcional sin cambio de resolución ni modo exclusivo. Habilitarla solo si el adaptador permite alfa premultiplicado. Ante un error, salir de la vista y liberar la ventana. Si pierde el foco, retirar la superposición. Esc cierra o cancela, Alt+F4 cierra y siempre se conserva el Administrador de tareas. No interceptar atajos del sistema. Sin bloqueo ni confinamiento del puntero.
- Registrar el atajo configurable únicamente mientras la aplicación esté activa, comprobar conflictos y liberarlo al salir. Proponer Ctrl+Alt+Espacio y evitar Alt+Espacio. Antes de habilitar el modo residente, incluir una salida de emergencia independiente de la cámara, una opción de cierre total en la bandeja y una prueba de pérdida de foco y fallo del renderizador.
- Captura local solo durante la vista activa, sin enviar, almacenar, copiar al portapapeles ni registrar fotogramas, títulos, rutas de otras aplicaciones o pulsaciones. Una lista de exclusión debe aplicarse antes de capturar. Al ocultar, detener sesiones, liberar texturas y anular resultados pendientes. La búsqueda solo recibe texto con la vista enfocada.
- Solo cambiar ventanas seleccionadas tras una acción inequívoca. Cancelar nunca cambia otras ventanas. Conservar visibilidad, posición, monitor, estado y tamaño previos para deshacer en la sesión. Revalidar identidad de la ventana, permisos y área de trabajo con DPI por monitor antes de operar. Si falla la segunda operación, restaurar la primera. No forzar el cierre, foco o privilegios de otra aplicación. Algunas aplicaciones recuerdan su última geometría. Desinstalar HoloDesk no revierte esos cambios.
- Renderizar bajo demanda y limitar la frecuencia de captura. Objetivo en reposo con la vista oculta inferior al 1 % de CPU y GPU, medido durante un minuto y comparado con la línea base. Liberar recursos al cerrar, sin procesos auxiliares supervivientes. No prometer riesgo cero ni borrar historiales gestionados por Windows.

## Arquitectura y comportamiento

Windows x64, Rust estable, edición 2021, MSVC y SDK de Windows 11. Para la captura por identificador de ventana, fijar como mínimo Windows 10 1903 y verificar compatibilidad con las versiones concretas de las dependencias. Probar primero en Windows 11. Mantener `Cargo.lock` en el proyecto y construir con `--locked`.

1. **Interfaz y renderizado.** `winit 0.30`, `wgpu 27` sobre DX12, DirectComposition con `DxgiFromVisual` y `PreMultiplied` validado en tiempo de ejecución. El backend DX12 de wgpu 24 expone solo superficies opacas. Cámara de perspectiva con `glam`, mallas cilíndricas con al menos 32 segmentos por panel, textura filtrada, bordes suaves y realce cian. Ratón y flechas orientan la cámara, rueda ajusta zoom. Separar la escena de la integración con Windows.
2. **Captura.** Abstraer la fuente de cada panel. Probar `windows-capture` o el crate `windows` con Windows.Graphics.Capture. Comparar adaptadores Intel y NVIDIA. Validar sincronización y transferencia D3D11 a DX12 en la misma GPU antes de afirmar que se evita la copia. Empezar por una ventana de prueba, luego tres a 30 FPS y medir antes de ampliar a siete. Usar un marcador si una ventana se minimiza, cierra o no permite captura.
3. **Interacción.** Intersección de rayos y paneles curvos. Clic o Enter para confirmar una ventana. Ctrl+clic marca hasta dos, Enter confirma el reparto 50/50. Aplicar `GetWindowPlacement`, `SetWindowPlacement`, `ShowWindow` y `SetWindowPos` solo sobre las elegidas. Ofrecer Deshacer y probar el fallo parcial.
4. **Filtro y legibilidad.** Excluir ventanas invisibles, propias, protegidas, sin título, herramientas flotantes y Program Manager. Priorizar el centro. Desde la 0.5.1, mostrar las minimizadas como tarjetas sin capturar su contenido. Evaluar perfiles personalizados en el futuro. Búsqueda por título o proceso. Opacidad de 0,15 a 1,0, valor inicial 0,85, transparencia por luminancia desactivada por defecto y brillo de selección. Verificar nitidez con texto real y mipmaps al reducir.
5. **Preferencias.** Solo en la edición instalada, guardar `%APPDATA%\HoloDesk\config.toml` con serde y toml. Validar límites, recuperar valores predeterminados ante datos corruptos sin sobrescribir el original. Registros opcionales locales, acotados y desactivados inicialmente.

## Instalador y desinstalación

Entregar un único `HoloDesk-Setup.exe` con Inno Setup en modo `PrivilegesRequired=lowest`, identidad estable y ruta por usuario `%LOCALAPPDATA%\Programs\HoloDesk`. Registrar la desinstalación para el usuario actual en Aplicaciones instaladas y crear un acceso en su menú Inicio. No iniciar la aplicación sin consentimiento. El inicio automático estará desmarcado por defecto y, de activarse, usará únicamente un valor propio en `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`. Nunca sobrescribir entradas ajenas. No solicitar desactivar Defender, SmartScreen ni controles de seguridad.

Al desinstalar, solicitar cierre ordenado al proceso de esta instalación, liberar atajos y capturas, ofrecer reintento o cancelación si sigue en uso y retirar ejecutables, accesos, valor de inicio si sigue siendo propio y registro de desinstalación. Preguntar si se desea borrar las preferencias y registros conocidos, conservarlos por defecto. No borrar carpetas recursivamente, seguir enlaces o usar comodines amplios. Retirar solo directorios vacíos. No afectar a archivos ajenos ni a otra copia portable. Verificar actualización, reinstalación y cancelación sin duplicados. Evaluar firma de código antes de distribución.

## Entregas y comprobaciones

| Etapa | Alcance | Condición para avanzar |
| --- | --- | --- |
| 0 | Herramientas y DX12 | Compilar con Rust y MSVC, comprobar soporte de alfa y renderizado de prueba |
| 1 | Portable con tres paneles sintéticos | Revisar cámara, transparencia real sobre el escritorio, salida, pérdida de foco y reposo. Sin captura ni reorganización |
| 2 | Portable con captura | Validar privacidad, sesiones detenidas al ocultar, selección de GPU, ventanas protegidas y coste en memoria |
| 3 | Selección y distribución | Probar cancelación, deshacer, DPI mixto, desconexión de monitor y cierre de ventanas durante la operación |
| 4 | Filtros, búsqueda y shaders | Evaluar legibilidad, rendimiento y perfiles con tres a siete ventanas |
| 5 | Bandeja e instalador | Validar primero la portable completa. Probar instalación y desinstalación en Windows de prueba antes de cualquier instalación en el equipo del usuario |

Comparar archivos, valores del registro, inicio, accesos, procesos, atajos y preferencias antes y después en un entorno desechable. Incluir archivos señuelo ajenos, inicio opcional, actualización, fallo, cierre en curso y las dos opciones de conservación de datos. Registrar versiones, resultado, incidencias y SHA-256 de los binarios. La autorización para instalar herramientas de desarrollo no autoriza instalar la aplicación.

## Referencias

- [Coordenadas de WINDOWPLACEMENT](https://learn.microsoft.com/en-us/windows/win32/api/winuser/ns-winuser-windowplacement), [bordes visibles y DPI](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-getwindowrect) y [restricciones de foco de Windows](https://learn.microsoft.com/en-us/windows/win32/api/winuser/nf-winuser-setforegroundwindow).

- [DirectComposition en wgpu](https://github.com/gfx-rs/wgpu/blob/v27.0.1/wgpu-types/src/instance.rs#L416-L434) y [modos de alfa en DX12](https://github.com/gfx-rs/wgpu/blob/v27.0.1/wgpu-hal/src/dx12/adapter.rs#L932-L944).
- [Captura de pantalla y superficies Direct3D11](https://learn.microsoft.com/en-us/windows/apps/develop/media-authoring-processing/screen-capture) y [captura por ventana](https://learn.microsoft.com/en-us/windows/win32/api/windows.graphics.capture.interop/nf-windows-graphics-capture-interop-igraphicscaptureiteminterop-createforwindow).
- [Inno Setup por usuario](https://jrsoftware.org/inno-setup/documentation/topic_setup_privilegesrequired.htm), [limpieza de archivos](https://jrsoftware.org/inno-setup/documentation/topic_uninstalldeletesection.htm) y [registro](https://jrsoftware.org/inno-setup/documentation/topic_registrysection.htm).
