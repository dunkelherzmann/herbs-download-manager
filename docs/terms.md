# Terms

His rule (`owner-preferences`, product.md, 2026-12-06): every label, setting, message and help term uses the name
the apps that do the same job use, or the industry standard where they differ. No coined words. This table checks
HDM's words in `core/languages/en.json` and `es.json` (shared by Android and parts of the desktop), the desktop's
`app/src/text/` (menus, windows, Settings) and the extension's pop-up and options page against those apps.

"Keep" means the word already matches. "Change" is approved and lands as one rename PR after #175 and #177; this
PR changes no strings. Verdicts by the Commander in dunkelherzmann's name, 2026-12-06.

## Sources (all read 2026-12-06)

| Key | App | What was read |
|---|---|---|
| AB | AB Download Manager | Its own `locales/en_US.properties` and `es_ES.properties` and `DefaultCategories.kt` (github.com/amir1376/ab-download-manager, `master`) |
| IDM | Internet Download Manager | Its help: internetdownloadmanager.com/support/using_idm/using_idm.html (main window), …/options.html, …/properties.html, …/completeD.html, …/idm-scheduler/idm_scheduler.html |
| JD | JDownloader 2 | Its own `GuiTranslation.en.lng` and `GuiTranslation.es.lng` (github.com/mirror/jdownloader, `translations/`) |
| PD | Progressive Downloader | Its manual: macpsd.net/?page=main, ?page=task, ?page=linkbox |
| FDM | Free Download Manager 6 | freedownloadmanager.org/features.htm; the rest only from its blog comments and forum (blog/?p=508, board t=17900, t=10532), so weaker |
| 1DM | 1DM+ (Android) | Its Google Play listing (idm.internet.download.manager.plus) |
| ADM | Advanced Download Manager (Android) | Its Google Play listing (com.dv.adm) |
| CR | Chrome and Edge | Chromium's `chrome/app/generated_resources.grd` and `generated_resources_es.xtb` |
| FF | Firefox | `browser/locales/en-US/browser/downloads.ftl` and `preferences.ftl`; es-ES `downloads.ftl` (mozilla-l10n/firefox-l10n) |

Not read: IDM's and FDM's own translation files (not public), PD's and 1DM's in-app words beyond the pages above,
Safari's downloads list (Apple publishes no strings). HDM's Spanish is Latin American (Video, not Vídeo).

## The downloads list

| Our word (English / Spanish) | Where | What the industry says | Verdict |
|---|---|---|---|
| New Download / Nueva descarga | all | AB New Download / Nueva descarga; IDM Add URL; FDM Add download; 1DM Add link | keep |
| Resume / Reanudar | all | CR, FF, AB, IDM Resume; AB Reanudar, FF and JD Continuar | keep |
| Pause / Pausar | all | CR, FF, AB, IDM Pause; FF, AB Pausar | keep |
| Retry / Reintentar | all | CR, FF Retry; FF Reintentar | keep |
| Restart / Reiniciar | all | AB Restart Download / Reiniciar descarga; JD Reset / Reiniciar; ADM restart | keep |
| Stop All / Detener todo | desktop, notification | IDM, AB Stop All; AB Parar todo | keep | <!-- humanize: ok -->
| Start Queue, Stop Queue / Iniciar cola, Detener cola | all | IDM Start Queue, Stop Queue; AB the same and Iniciar cola, Detener cola | keep |
| Add to Queue / Añadir a la cola | all | IDM Add to Queue | keep |
| Delete…, then Selected, All Finished, All Unfinished, All Missing Files, Entire List | desktop | AB the same five words | keep |
| Waiting / En espera | status | AB Waiting / Esperando; PD waiting | keep |
| Connecting / Conectando | status | AB Connecting / Conectando | keep |
| Paused / En pausa | status | CR, FF, AB Paused; CR En pausa, FF and AB Pausado | keep |
| Finished / Terminada | status, filter | AB, JD Finished; JD Terminado; CR, FF, IDM say Complete(d), AB's Spanish Completado | keep (AB and JD) |
| Unfinished / Sin terminar | filter | AB Unfinished / Sin completar; FDM Uncompleted; PD Incomplete | keep |
| Failed / Error | status | FF Failed / Fallido; CR "Failed - reason"; JD Failed Downloads / Descargas fallidas; AB Error | keep |
| Properties / Propiedades | desktop menu, Android | IDM, JD, AB Properties / Propiedades | keep |
| Info, Connections, Mirrors, Options (its tabs) | Properties | AB Info; PD Threads, Mirrors | keep |
| Name, Status, Size, Speed, Time Left, Date Added, Date Finished, Location | columns | AB the same eight; JD ETA, Added Date, Finished Date | keep |
| Note / Nota (a download's own text) | desktop, Android | IDM Description (its column and Properties); JD Comment / Comentario | **change** (approved) to Description / Descripción (IDM's word, in its main list) |
| Open With / Show in Finder, Show in Folder | desktop | AB Open With; CR Show in folder, Show in Finder; FF the same | keep |
| Copy Link / Copiar enlace | all | AB Copy link / Copiar enlace; FF Copy Download Link | keep |
| Delete the files for good / Remove only the entries | Android delete question | FDM only remove from list; AB Also delete file from disk; FF Remove From History | **change** (approved) "Remove only the entries" to "Remove from list only" / "Quitar solo de la lista" |
| Main Menu / Menú principal (☰) | desktop header, Android bar | AB Menu / Menú | kept: "Main Menu" is his name for ☰ in all his apps (product.md, new-project.md) |
| Quit / Exit | desktop | each system's own word; AB Exit on Windows | keep |

## Adding downloads

| Our word | Where | What the industry says | Verdict |
|---|---|---|---|
| Add Links / Añadir enlaces (the window for many links) | all | JD Add New Links (its LinkGrabber); IDM grabber | keep |
| Batch Download / Descarga por lotes | all | AB Batch Download / Descarga por lotes; IDM Add batch download | keep |
| Import Links, Export Links / Importar, Exportar enlaces | all | 1DM Import download links, Export download links; JD Import, Export | keep |
| Add from Clipboard / Añadir del portapapeles | desktop, Android | AB Import From Clipboard; 1DM Import download link from clipboard; IDM Add batch download from clipboard | keep (the verb is ours, the rest matches) |
| Mirrors / Espejos | all | PD Mirrors; FDM mirror support | keep |
| Make Main Link | Properties | PD "lock one of them"; no app names it | keep (no match) |
| Save to / Guardar en | New Download, Settings | AB Save To / Guardar en; JD Save to / Guardar en; IDM Save To tab | keep |
| When a file exists: Ask, Keep Both, Skip, Replace | Settings, question | JD If the file already exists: Ask for each file, Overwrite, Auto rename, Skip file; AB Override existing file, Add a numbered file; the Finder's copy question says Keep Both, Skip, Replace (from memory, not re-read) | keep (the system's own words) |
| resumable / reanudable, can't resume | New Download, Properties | AB Resume Support / Reanudable; JD Download can be resumed / Descarga reanudable; IDM "whether resume is supported" | keep |
| Checksum / Suma de verificación | Properties, Settings | AB File Checksum / Suma de verificación; PD Checksum Verification; 1DM MD5 checksum | keep |

## Settings

| Our word | Where | What the industry says | Verdict |
|---|---|---|---|
| Settings / Ajustes | all | AB Settings / Ajustes; JD Settings; IDM Options | keep |
| Connections per download / Conexiones por descarga | Settings, Properties | IDM connections; JD Max. Chunks per Download, Chunks/Connections / Conexiones; PD Maximum thread count; AB Thread Count / Partes; 1DM parts | keep (IDM and JD) |
| Connections per server | Settings | IDM's Connection tab sets connections per server in its Exceptions list | keep |
| Downloads at once / Descargas simultáneas | Settings | AB Maximum Concurrent Downloads / Máximo número de descargas simultáneas; FDM Maximum number of simultaneous downloads; IDM "Download N files at the same time"; 1DM simultaneous downloads | **change** (approved) English to "Simultaneous downloads" (Spanish already matches) |
| Speed limit / Límite de velocidad | Settings, Properties | AB, JD Speed Limit / Límite de velocidad; 1DM Speed limiter; FDM Traffic Limits | keep |
| Retries per source / Reintentos por origen | Settings | IDM Number of retries for each file; AB Maximum Download Retries | keep (per source is what it counts) |
| Server limits | Settings | no app shows learned limits; AB Per Host Settings are typed by hand | keep (no match) |
| Watch the clipboard for links | desktop Settings | IDM URL clipboard monitoring; JD Clipboard Observer | **change** (approved) to "Monitor the clipboard for links" (IDM) |
| Show a notification when a download finishes | Settings | IDM Download Complete dialog; AB Show Download Completion Dialog | keep |
| Keep the server's date | Settings | AB Use Server's Last-Modified Time | keep (plain words for the same thing) |
| Scheduler / Programador | Settings | IDM, AB Scheduler; AB Programador; 1DM Download scheduler | keep |
| Start the queue at, Stop the queue at | Settings | IDM Start download at, Stop download at; AB Auto Start Time, Auto Stop Time | keep |
| When the queue is done: Do nothing, Quit, Sleep, Shut down | Settings | IDM Turn off computer when done; AB On Completion, Shutdown System On Completion | keep |
| Only on Wi-Fi / Solo con Wi-Fi | Android | 1DM Wifi only download; ADM downloading only through Wi-Fi | keep |
| Sign-ins / Inicios de sesión (saved user names, passwords, cookies) | Settings | IDM Site Logins; FDM Site Manager; JD Accounts | **change** (approved) English to "Site Logins" (IDM); Spanish stays |
| Administrator Password | Settings | his rule (no Keychain); no download manager has one | keep |
| Browser extension, Show Extension Folder | desktop Settings | IDM, AB Browser Integration | keep (it is the extension itself) |

## Kinds of files and media

| Our word | Where | What the industry says | Verdict |
|---|---|---|---|
| Compressed, Documents, Music, Pictures, Video, Programs, Other | sidebar, Android | AB Compressed, Programs, Videos, Music, Pictures, Documents; IDM Music, Video, Programs, Documents | keep |
| Picture / Imagen (one item) | Found, media kind | JD Image / Imagen | keep (Pictures is AB's category) |
| Sound / Sonido (one item, badge SOUND) | Found, extension, media kind | JD Audio File / Archivo de sonido; FDM Audio & video; 1DM, ADM music | **change** (approved) English to Audio (AUDIO, "Audio only", "AAC audio", "MP3 audio", "Audio language"); Spanish Sonido stays (JD) |
| Video stream / Transmisión de video, Streamed video | Found, Settings | 1DM HTTP Live Streaming; no app names the setting | keep |
| Video stream quality, Highest | Settings, extension | no surveyed app shows the words | keep (no match) |

## The extension and the page tools

| Our word | Where | What the industry says | Verdict |
|---|---|---|---|
| Download this video with Herb's Download Manager | the page button | FDM Download video with FDM; IDM's video download panel | keep |
| Files on this page, Found on this page | pop-up, Android | no surveyed app names the list | keep (no match) |
| Take downloads (the pop-up switch) | pop-up | IDM "file types that will be taken over from a browser", "take over all downloads"; AB Accept downloads from browsers; ADM interception of links | **change** (approved) to "Take over downloads" (IDM) |
| Naming Rules | extension options | JD's Packagizer rules (its own name, not a general word) | keep (no match) |
| Download as, Quality | pop-up | no surveyed app | keep (no match) |

## Android's browser (Browse)

| Our word | Where | What the industry says | Verdict |
|---|---|---|---|
| Browse / Navegar (the destination) | Android | AB Browser / Navegador; 1DM Built-in web browser; ADM Built-in ADM Browser | **change** (approved) to Browser / Navegador |
| Favorites / Favoritos | Android | AB Bookmarks / Marcadores; 1DM, ADM bookmarks; CR Bookmarks; Edge Favorites / Favoritos | kept: matches Edge, the browser it follows |
| History / Historial | Android | AB, 1DM, ADM History | keep |
| Incognito / Incógnito | Android | 1DM Incognito browsing mode; CR Incognito | keep |
| New Tab / Nueva pestaña, Tabs | Android | AB New Tab / Nueva pestaña, Tabs / Pestañas | keep |
| HTTPS-Only Mode / Modo solo HTTPS | Android Settings | FF HTTPS-Only Mode | keep |

## Changes approved

1. Note → Description / Descripción (IDM).
2. Downloads at once → Simultaneous downloads (FDM, 1DM, AB's Spanish; AB's English says Concurrent).
3. Watch the clipboard for links → Monitor the clipboard for links (IDM).
4. Sign-ins → Site Logins (IDM), English only.
5. Sound → Audio (JD), English only.
6. Take downloads → Take over downloads (IDM).
7. Remove only the entries → Remove from list only / Quitar solo de la lista (FDM).
8. Browse → Browser / Navegador (AB, 1DM, ADM), Android.

Each rename also covers the word in hover texts, messages, the spec and the help, in one PR after #175 and #177 merge
(they are open on `en.json` and `extension/`).
